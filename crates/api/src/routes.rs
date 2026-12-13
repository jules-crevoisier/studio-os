use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use studio_core::{
    process::{ProcessTemplate, StepKind, StepStatus, Audience},
    templates,
};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use uuid::Uuid;

use crate::{
    AppState,
    error::{ApiError, ApiResult},
    steps::unlock_ready_steps,
};

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/api/templates", get(list_templates))
        .route("/api/studios", get(list_studios).post(create_studio))
        .route(
            "/api/studios/{studio}/clients",
            get(list_clients).post(create_client),
        )
        .route(
            "/api/studios/{studio}/projects",
            get(list_projects).post(create_project),
        )
        .route("/api/studios/{studio}/projects/{project}", get(get_project))
        .route(
            "/api/studios/{studio}/projects/{project}/steps/{key}/status",
            post(set_step_status),
        )
        .layer(CorsLayer::permissive())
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

// ---------- Studios ----------

#[derive(Serialize, sqlx::FromRow)]
struct Studio {
    id: Uuid,
    name: String,
    slug: String,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct NewStudio {
    name: String,
    slug: String,
}

async fn list_studios(State(s): State<AppState>) -> ApiResult<Json<Vec<Studio>>> {
    let rows = sqlx::query_as("SELECT * FROM studios ORDER BY created_at")
        .fetch_all(&s.db)
        .await?;
    Ok(Json(rows))
}

async fn create_studio(
    State(s): State<AppState>,
    Json(input): Json<NewStudio>,
) -> ApiResult<Json<Studio>> {
    if input.name.trim().is_empty() || input.slug.trim().is_empty() {
        return Err(ApiError::BadRequest("nom et slug obligatoires".into()));
    }
    let row = sqlx::query_as("INSERT INTO studios (id, name, slug) VALUES ($1, $2, $3) RETURNING *")
        .bind(Uuid::new_v4())
        .bind(input.name.trim())
        .bind(input.slug.trim())
        .fetch_one(&s.db)
        .await?;
    Ok(Json(row))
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
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct NewClient {
    name: String,
    company: Option<String>,
    email: String,
    #[serde(default = "default_locale")]
    locale: String,
}

fn default_locale() -> String {
    "fr".into()
}

async fn list_clients(
    State(s): State<AppState>,
    Path(studio): Path<Uuid>,
) -> ApiResult<Json<Vec<Client>>> {
    let rows = sqlx::query_as("SELECT * FROM clients WHERE studio_id = $1 ORDER BY name")
        .bind(studio)
        .fetch_all(&s.db)
        .await?;
    Ok(Json(rows))
}

async fn create_client(
    State(s): State<AppState>,
    Path(studio): Path<Uuid>,
    Json(input): Json<NewClient>,
) -> ApiResult<Json<Client>> {
    if input.name.trim().is_empty() || !input.email.contains('@') {
        return Err(ApiError::BadRequest("nom et e-mail valides obligatoires".into()));
    }
    let row = sqlx::query_as(
        "INSERT INTO clients (id, studio_id, name, company, email, locale)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING *",
    )
    .bind(Uuid::new_v4())
    .bind(studio)
    .bind(input.name.trim())
    .bind(input.company.as_deref().map(str::trim).filter(|c| !c.is_empty()))
    .bind(input.email.trim())
    .bind(&input.locale)
    .fetch_one(&s.db)
    .await?;
    Ok(Json(row))
}

// ---------- Projets ----------

#[derive(Serialize, sqlx::FromRow)]
struct ProjectSummary {
    id: Uuid,
    client_id: Uuid,
    client_name: String,
    name: String,
    steps_total: i64,
    steps_done: i64,
    current_stage: Option<String>,
    created_at: DateTime<Utc>,
}

async fn list_projects(
    State(s): State<AppState>,
    Path(studio): Path<Uuid>,
) -> ApiResult<Json<Vec<ProjectSummary>>> {
    let rows = sqlx::query_as(
        "SELECT p.id, p.client_id, c.name AS client_name, p.name, p.created_at,
                COUNT(st.key) AS steps_total,
                COUNT(st.key) FILTER (WHERE st.status IN ('done', 'skipped')) AS steps_done,
                (SELECT step->>'stage' FROM jsonb_array_elements(p.process->'steps') WITH ORDINALITY AS t(step, i)
                  JOIN project_steps s2 ON s2.project_id = p.id AND s2.key = step->>'key'
                  WHERE s2.status NOT IN ('done', 'skipped') ORDER BY i LIMIT 1) AS current_stage
         FROM projects p
         JOIN clients c ON c.id = p.client_id
         LEFT JOIN project_steps st ON st.project_id = p.id
         WHERE p.studio_id = $1
         GROUP BY p.id, c.name
         ORDER BY p.created_at DESC",
    )
    .bind(studio)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewProject {
    client_id: Uuid,
    name: String,
    /// Identifiant d'un template intégré (ex. `identite-de-marque`).
    template: String,
}

async fn create_project(
    State(s): State<AppState>,
    Path(studio): Path<Uuid>,
    Json(input): Json<NewProject>,
) -> ApiResult<Json<ProjectDetail>> {
    let template = templates::builtin()
        .into_iter()
        .find(|(id, _)| *id == input.template)
        .map(|(_, t)| t)
        .ok_or_else(|| ApiError::BadRequest(format!("template inconnu : {}", input.template)))?;
    template
        .validate()
        .map_err(|e| ApiError::BadRequest(e.to_string()))?;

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
        "INSERT INTO projects (id, studio_id, client_id, name, process) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(studio)
    .bind(input.client_id)
    .bind(input.name.trim())
    .bind(serde_json::to_value(&template)?)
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
    Path((studio, project)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<ProjectDetail>> {
    load_project(&s, studio, project).await.map(Json)
}

#[derive(Deserialize)]
struct StatusChange {
    status: StepStatus,
}

async fn set_step_status(
    State(s): State<AppState>,
    Path((studio, project, key)): Path<(Uuid, Uuid, String)>,
    Json(input): Json<StatusChange>,
) -> ApiResult<Json<ProjectDetail>> {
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
