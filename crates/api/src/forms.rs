//! Questionnaires clients : création à partir des steps `Form` d'un projet,
//! lien public pour répondre, brouillon, soumission et profil de marque.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use chrono::{DateTime, Utc};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Transaction};
use studio_core::{
    forms::{Answers, FormDefinition, Profile},
    process::{ProcessTemplate, StepStatus},
    templates,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::MemberSession,
    error::{ApiError, ApiResult},
    steps::unlock_ready_steps,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/form-templates", get(list_templates))
        .route("/api/studios/{studio}/projects/{project}/forms", get(list_project_forms))
        .route("/api/public/forms/{token}", get(get_public).put(save_public))
}

fn new_token() -> String {
    let bytes: [u8; 24] = rand::rng().random();
    hex::encode(bytes)
}

/// Crée les questionnaires des steps `Form` d'un projet qui vient d'être lancé.
pub async fn create_for_project(
    tx: &mut Transaction<'_, Postgres>,
    studio: Uuid,
    project: Uuid,
    template: &ProcessTemplate,
) -> ApiResult<()> {
    let forms = templates::builtin_forms();
    for step in &template.steps {
        let Some(form_id) = &step.form else { continue };
        let def = forms
            .iter()
            .find(|(id, _)| id == form_id)
            .map(|(_, f)| f)
            .ok_or_else(|| ApiError::BadRequest(format!("formulaire inconnu : {form_id}")))?;
        sqlx::query(
            "INSERT INTO form_requests (id, studio_id, project_id, step_key, form_id, definition, token)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(Uuid::new_v4())
        .bind(studio)
        .bind(project)
        .bind(&step.key)
        .bind(form_id)
        .bind(serde_json::to_value(def)?)
        .bind(new_token())
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

#[derive(Serialize)]
struct TemplateOut {
    id: &'static str,
    #[serde(flatten)]
    form: FormDefinition,
}

async fn list_templates() -> Json<Vec<TemplateOut>> {
    Json(
        templates::builtin_forms()
            .into_iter()
            .map(|(id, form)| TemplateOut { id, form })
            .collect(),
    )
}

#[derive(Serialize, sqlx::FromRow)]
struct ProjectForm {
    step_key: String,
    form_id: String,
    token: String,
    answers: serde_json::Value,
    profile: Option<serde_json::Value>,
    submitted_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
}

async fn list_project_forms(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, project)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<ProjectForm>>> {
    auth.check_studio(studio)?;
    let rows = sqlx::query_as(
        "SELECT step_key, form_id, token, answers, profile, submitted_at, updated_at
         FROM form_requests WHERE studio_id = $1 AND project_id = $2 ORDER BY created_at",
    )
    .bind(studio)
    .bind(project)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

// ---------- Côté client (lien public) ----------

#[derive(sqlx::FromRow)]
struct FormRow {
    id: Uuid,
    project_id: Uuid,
    step_key: String,
    definition: serde_json::Value,
    answers: serde_json::Value,
    profile: Option<serde_json::Value>,
    submitted_at: Option<DateTime<Utc>>,
    studio_name: String,
    client_name: String,
    step_status: String,
}

const FORM_BY_TOKEN: &str = "SELECT f.id, f.project_id, f.step_key, f.definition, f.answers, f.profile, f.submitted_at,
        st.name AS studio_name, c.name AS client_name, ps.status AS step_status
 FROM form_requests f
 JOIN studios st ON st.id = f.studio_id
 JOIN projects p ON p.id = f.project_id
 JOIN clients c ON c.id = p.client_id
 JOIN project_steps ps ON ps.project_id = f.project_id AND ps.key = f.step_key
 WHERE f.token = $1";

#[derive(Serialize)]
struct PublicForm {
    studio_name: String,
    client_name: String,
    form: FormDefinition,
    answers: serde_json::Value,
    /// Le questionnaire est ouvert (son step n'attend plus de prérequis).
    open: bool,
    submitted_at: Option<DateTime<Utc>>,
    profile: Option<serde_json::Value>,
}

async fn load_by_token(s: &AppState, token: &str) -> ApiResult<FormRow> {
    if token.len() != 48 {
        return Err(ApiError::NotFound);
    }
    sqlx::query_as(FORM_BY_TOKEN)
        .bind(token)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn get_public(State(s): State<AppState>, Path(token): Path<String>) -> ApiResult<Json<PublicForm>> {
    let f = load_by_token(&s, &token).await?;
    Ok(Json(PublicForm {
        studio_name: f.studio_name,
        client_name: f.client_name,
        form: serde_json::from_value(f.definition)?,
        answers: f.answers,
        open: f.step_status != StepStatus::Locked.as_str(),
        submitted_at: f.submitted_at,
        profile: f.profile,
    }))
}

#[derive(Deserialize)]
struct SaveForm {
    answers: Answers,
    /// `false` : brouillon (reprise plus tard). `true` : envoi définitif.
    #[serde(default)]
    submit: bool,
}

#[derive(Serialize)]
struct SaveResult {
    saved: bool,
    submitted: bool,
    profile: Option<Profile>,
}

async fn save_public(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Json(input): Json<SaveForm>,
) -> ApiResult<Json<SaveResult>> {
    let f = load_by_token(&s, &token).await?;
    if f.submitted_at.is_some() {
        return Err(ApiError::Conflict("questionnaire déjà envoyé".into()));
    }
    if f.step_status == StepStatus::Locked.as_str() {
        return Err(ApiError::BadRequest("ce questionnaire n'est pas encore ouvert".into()));
    }
    let def: FormDefinition = serde_json::from_value(f.definition)?;

    if !input.submit {
        sqlx::query("UPDATE form_requests SET answers = $2, updated_at = now() WHERE id = $1")
            .bind(f.id)
            .bind(serde_json::to_value(&input.answers)?)
            .execute(&s.db)
            .await?;
        return Ok(Json(SaveResult { saved: true, submitted: false, profile: None }));
    }

    let errors = def.check_answers(&input.answers);
    if !errors.is_empty() {
        return Err(ApiError::Invalid(errors));
    }
    let profile = def.profile(&input.answers);

    let mut tx = s.db.begin().await?;
    let updated = sqlx::query(
        "UPDATE form_requests SET answers = $2, profile = $3, submitted_at = now(), updated_at = now()
         WHERE id = $1 AND submitted_at IS NULL",
    )
    .bind(f.id)
    .bind(serde_json::to_value(&input.answers)?)
    .bind(serde_json::to_value(&profile)?)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(ApiError::Conflict("questionnaire déjà envoyé".into()));
    }
    // L'envoi termine le step et déclenche la suite du process.
    sqlx::query(
        "UPDATE project_steps SET status = 'done', finished_at = now(), updated_at = now()
         WHERE project_id = $1 AND key = $2",
    )
    .bind(f.project_id)
    .bind(&f.step_key)
    .execute(&mut *tx)
    .await?;
    let (process,): (serde_json::Value,) = sqlx::query_as("SELECT process FROM projects WHERE id = $1")
        .bind(f.project_id)
        .fetch_one(&mut *tx)
        .await?;
    let template: ProcessTemplate = serde_json::from_value(process)?;
    unlock_ready_steps(&mut tx, f.project_id, &template).await?;
    tx.commit().await?;

    Ok(Json(SaveResult { saved: true, submitted: true, profile: Some(profile) }))
}
