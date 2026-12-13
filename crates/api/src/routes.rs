use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use studio_core::{
    process::{ProcessTemplate, StepKind, StepStatus, Audience},
    templates,
};
use tower_http::trace::TraceLayer;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{self, MemberSession},
    error::{ApiError, ApiResult},
    steps::unlock_ready_steps,
};

pub fn router(state: AppState) -> Router {
    Router::new()
        .merge(auth::router())
        .merge(crate::forms::router())
        .merge(crate::paperwork::router())
        .merge(crate::room::router())
        .merge(crate::boards::router())
        .merge(crate::brandhub::router())
        .merge(crate::work::router())
        .merge(crate::finance::router())
        .merge(crate::library::router())
        .merge(crate::documents::router())
        .merge(crate::stripe::router())
        .merge(crate::processes::router())
        .merge(crate::artifacts::router())
        .merge(crate::canvas::router())
        .route("/health", get(|| async { "ok" }))
        .route("/api/templates", get(list_templates))
        .route(
            "/api/studios/{studio}/clients",
            get(list_clients).post(create_client),
        )
        .route("/api/studios/{studio}/clients/{client}", axum::routing::put(update_client))
        .route(
            "/api/studios/{studio}/projects",
            get(list_projects).post(create_project),
        )
        .route("/api/studios/{studio}/projects/{project}", get(get_project))
        .route(
            "/api/studios/{studio}/projects/{project}/steps/{key}/status",
            post(set_step_status),
        )
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[derive(Serialize)]
struct TemplateOut {
    id: &'static str,
    #[serde(flatten)]
    template: ProcessTemplate,
}

async fn list_templates() -> Json<Vec<TemplateOut>> {
    Json(
        templates::builtin()
            .into_iter()
            .map(|(id, template)| TemplateOut { id, template })
            .collect(),
    )
}

// ---------- Clients ----------

#[derive(Serialize, sqlx::FromRow)]
struct Client {
    id: Uuid,
    studio_id: Uuid,
    name: String,
    company: Option<String>,
    email: String,
    locale: String,
    color: String,
    billing_address: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct NewClient {
    name: String,
    company: Option<String>,
    email: String,
    #[serde(default = "default_locale")]
    locale: String,
    #[serde(default)]
    color: Option<String>,
}

fn valid_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
}

fn default_locale() -> String {
    "fr".into()
}

async fn list_clients(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
) -> ApiResult<Json<Vec<Client>>> {
    auth.check_studio(studio)?;
    let rows = sqlx::query_as("SELECT * FROM clients WHERE studio_id = $1 ORDER BY name")
        .bind(studio)
        .fetch_all(&s.db)
        .await?;
    Ok(Json(rows))
}

async fn create_client(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(input): Json<NewClient>,
) -> ApiResult<Json<Client>> {
    auth.check_studio(studio)?;
    if input.name.trim().is_empty() || !input.email.contains('@') {
        return Err(ApiError::BadRequest("nom et e-mail valides obligatoires".into()));
    }
    let row = sqlx::query_as(
        "INSERT INTO clients (id, studio_id, name, company, email, locale, color)
         VALUES ($1, $2, $3, $4, $5, $6, COALESCE($7, '#6366f1')) RETURNING *",
    )
    .bind(Uuid::new_v4())
    .bind(studio)
    .bind(input.name.trim())
    .bind(input.company.as_deref().map(str::trim).filter(|c| !c.is_empty()))
    .bind(input.email.trim())
    .bind(&input.locale)
    .bind(input.color.as_deref().filter(|c| valid_color(c)))
    .fetch_one(&s.db)
    .await?;
    Ok(Json(row))
}

#[derive(Deserialize)]
struct ClientEdit {
    name: String,
    company: Option<String>,
    email: String,
    color: String,
    billing_address: Option<String>,
}

async fn update_client(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, client)): Path<(Uuid, Uuid)>,
    Json(v): Json<ClientEdit>,
) -> ApiResult<Json<Client>> {
    auth.check_studio(studio)?;
    if v.name.trim().is_empty() || !v.email.contains('@') || !valid_color(&v.color) {
        return Err(ApiError::BadRequest("nom, e-mail et couleur valides obligatoires".into()));
    }
    let opt = |o: &Option<String>| o.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
    let row = sqlx::query_as(
        "UPDATE clients SET name = $3, company = $4, email = $5, color = $6, billing_address = $7
         WHERE id = $1 AND studio_id = $2 RETURNING *",
    )
    .bind(client)
    .bind(studio)
    .bind(v.name.trim())
    .bind(opt(&v.company))
    .bind(v.email.trim())
    .bind(&v.color)
    .bind(opt(&v.billing_address))
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(row))
}

// ---------- Projets ----------

#[derive(Serialize)]
struct PhaseProgress {
    name: String,
    total: usize,
    done: usize,
}

#[derive(Serialize)]
struct ProjectSummary {
    id: Uuid,
    client_id: Uuid,
    client_name: String,
    client_color: String,
    name: String,
    phases: Vec<PhaseProgress>,
    /// Première phase non terminée (`None` si tout est fait).
    current_phase: Option<String>,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    created_at: DateTime<Utc>,
}

type ProjectRow = (Uuid, Uuid, String, String, String, serde_json::Value, Option<NaiveDate>, Option<NaiveDate>, DateTime<Utc>);

async fn list_projects(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
) -> ApiResult<Json<Vec<ProjectSummary>>> {
    auth.check_studio(studio)?;
    let projects: Vec<ProjectRow> = sqlx::query_as(
        "SELECT p.id, p.client_id, c.name, c.color, p.name, p.process, p.start_date, p.end_date, p.created_at
         FROM projects p JOIN clients c ON c.id = p.client_id
         WHERE p.studio_id = $1 ORDER BY p.created_at DESC",
    )
    .bind(studio)
    .fetch_all(&s.db)
    .await?;
    let steps: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT s.project_id, s.key, s.status FROM project_steps s
         JOIN projects p ON p.id = s.project_id WHERE p.studio_id = $1",
    )
    .bind(studio)
    .fetch_all(&s.db)
    .await?;

    let mut out = Vec::with_capacity(projects.len());
    for (id, client_id, client_name, client_color, name, process, start_date, end_date, created_at) in projects {
        let template: ProcessTemplate = serde_json::from_value(process)?;
        let status_of = |key: &str| {
            steps
                .iter()
                .find(|(p, k, _)| *p == id && k == key)
                .and_then(|(_, _, st)| StepStatus::parse(st))
        };
        let phases: Vec<PhaseProgress> = template
            .stages
            .iter()
            .map(|stage| {
                let in_stage: Vec<_> = template.steps.iter().filter(|t| &t.stage == stage).collect();
                PhaseProgress {
                    name: stage.clone(),
                    total: in_stage.len(),
                    done: in_stage
                        .iter()
                        .filter(|t| status_of(&t.key).is_some_and(StepStatus::is_finished))
                        .count(),
                }
            })
            .collect();
        let current_phase = phases.iter().find(|p| p.done < p.total).map(|p| p.name.clone());
        out.push(ProjectSummary {
            id,
            client_id,
            client_name,
            client_color,
            name,
            phases,
            current_phase,
            start_date,
            end_date,
            created_at,
        });
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
struct NewProject {
    client_id: Uuid,
    name: String,
    /// Identifiant d'un template intégré (ex. `identite-de-marque`).
    template: String,
    #[serde(default)]
    start_date: Option<NaiveDate>,
    #[serde(default)]
    end_date: Option<NaiveDate>,
}

async fn create_project(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(input): Json<NewProject>,
) -> ApiResult<Json<ProjectDetail>> {
    auth.check_studio(studio)?;
    let template = crate::processes::resolve(&s, studio, &input.template).await?;
    template
        .validate()
        .map_err(|e| ApiError::BadRequest(e.to_string()))?;
    if let (Some(a), Some(b)) = (input.start_date, input.end_date) {
        if b < a {
            return Err(ApiError::BadRequest("la date de fin précède la date de début".into()));
        }
    }
    if input.name.trim().is_empty() {
        return Err(ApiError::BadRequest("nom du projet obligatoire".into()));
    }

    let mut tx = s.db.begin().await?;
    let client: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM clients WHERE id = $1 AND studio_id = $2")
            .bind(input.client_id)
            .bind(studio)
            .fetch_optional(&mut *tx)
            .await?;
    if client.is_none() {
        return Err(ApiError::BadRequest("client inconnu pour ce studio".into()));
    }

    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO projects (id, studio_id, client_id, name, process, start_date, end_date, template_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(studio)
    .bind(input.client_id)
    .bind(input.name.trim())
    .bind(serde_json::to_value(&template)?)
    .bind(input.start_date)
    .bind(input.end_date)
    .bind(&input.template)
    .execute(&mut *tx)
    .await?;

    let statuses = template.initial_statuses();
    for (pos, step) in template.steps.iter().enumerate() {
        sqlx::query(
            "INSERT INTO project_steps (project_id, key, position, status) VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(&step.key)
        .bind(pos as i32)
        .bind(statuses[&step.key].as_str())
        .execute(&mut *tx)
        .await?;
    }
    crate::forms::create_for_project(&mut tx, studio, id, &template).await?;
    tx.commit().await?;
    load_project(&s, studio, id).await.map(Json)
}

#[derive(Serialize)]
struct StepOut {
    key: String,
    title: String,
    stage: String,
    kind: StepKind,
    audience: Audience,
    status: StepStatus,
    finished_at: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
struct ProjectDetail {
    id: Uuid,
    name: String,
    client: Client,
    stages: Vec<String>,
    steps: Vec<StepOut>,
    created_at: DateTime<Utc>,
}

async fn load_project(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<ProjectDetail> {
    let (name, client_id, process, created_at): (String, Uuid, serde_json::Value, DateTime<Utc>) =
        sqlx::query_as(
            "SELECT name, client_id, process, created_at FROM projects WHERE id = $1 AND studio_id = $2",
        )
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let template: ProcessTemplate = serde_json::from_value(process)?;
    let client: Client = sqlx::query_as("SELECT * FROM clients WHERE id = $1")
        .bind(client_id)
        .fetch_one(&s.db)
        .await?;
    let rows: Vec<(String, String, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT key, status, finished_at FROM project_steps WHERE project_id = $1 ORDER BY position",
    )
    .bind(id)
    .fetch_all(&s.db)
    .await?;
    let steps = rows
        .into_iter()
        .filter_map(|(key, status, finished_at)| {
            let t = template.steps.iter().find(|t| t.key == key)?;
            Some(StepOut {
                title: t.title.clone(),
                stage: t.stage.clone(),
                kind: t.kind,
                audience: t.audience,
                status: StepStatus::parse(&status)?,
                finished_at,
                key,
            })
        })
        .collect();
    Ok(ProjectDetail {
        id,
        name,
        client,
        stages: template.stages,
        steps,
        created_at,
    })
}

async fn get_project(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, project)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<ProjectDetail>> {
    auth.check_studio(studio)?;
    load_project(&s, studio, project).await.map(Json)
}

#[derive(Deserialize)]
struct StatusChange {
    status: StepStatus,
}

async fn set_step_status(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, project, key)): Path<(Uuid, Uuid, String)>,
    Json(input): Json<StatusChange>,
) -> ApiResult<Json<ProjectDetail>> {
    auth.check_studio(studio)?;
    let mut tx = s.db.begin().await?;
    let (process,): (serde_json::Value,) =
        sqlx::query_as("SELECT process FROM projects WHERE id = $1 AND studio_id = $2 FOR UPDATE")
            .bind(project)
            .bind(studio)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ApiError::NotFound)?;
    let template: ProcessTemplate = serde_json::from_value(process)?;

    let (current,): (String,) =
        sqlx::query_as("SELECT status FROM project_steps WHERE project_id = $1 AND key = $2")
            .bind(project)
            .bind(&key)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ApiError::NotFound)?;
    let current = StepStatus::parse(&current).ok_or(ApiError::NotFound)?;

    // Un step verrouillé ne peut qu'être déverrouillé à la main (`ready`) ou sauté.
    if current == StepStatus::Locked
        && !matches!(input.status, StepStatus::Ready | StepStatus::Skipped)
    {
        return Err(ApiError::BadRequest(
            "ce step attend encore ses prérequis".into(),
        ));
    }
    let finished_at = input.status.is_finished().then(Utc::now);
    sqlx::query(
        "UPDATE project_steps SET status = $3, finished_at = $4, updated_at = now()
         WHERE project_id = $1 AND key = $2",
    )
    .bind(project)
    .bind(&key)
    .bind(input.status.as_str())
    .bind(finished_at)
    .execute(&mut *tx)
    .await?;

    unlock_ready_steps(&mut tx, project, &template).await?;
    tx.commit().await?;
    load_project(&s, studio, project).await.map(Json)
}
