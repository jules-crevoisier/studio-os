//! Process du studio : les process intégrés (lecture seule) servent de point
//! de départ ; le studio les duplique puis modifie phases et étapes. Un projet
//! garde une copie du process au lancement, donc modifier un process ne
//! change pas les projets en cours.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use studio_core::{process::ProcessTemplate, templates};
use uuid::Uuid;

use crate::{
    AppState,
    auth::MemberSession,
    error::{ApiError, ApiResult},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/studios/{studio}/templates", get(list).post(create))
        .route("/api/studios/{studio}/templates/{id}", axum::routing::put(update).delete(remove))
        .route("/api/studios/{studio}/templates/{id}/default", post(make_default))
}

#[derive(Serialize)]
pub struct TemplateOut {
    id: String,
    builtin: bool,
    is_default: bool,
    /// Projets lancés avec ce process.
    projects: i64,
    #[serde(flatten)]
    template: ProcessTemplate,
}

async fn list_all(s: &AppState, studio: Uuid) -> ApiResult<Vec<TemplateOut>> {
    let custom: Vec<(Uuid, sqlx::types::Json<ProcessTemplate>)> = sqlx::query_as(
        "SELECT id, definition FROM process_templates WHERE studio_id = $1 ORDER BY created_at",
    )
    .bind(studio)
    .fetch_all(&s.db)
    .await?;
    let counts: Vec<(Option<String>, i64)> =
        sqlx::query_as("SELECT template_id, COUNT(*) FROM projects WHERE studio_id = $1 GROUP BY template_id")
            .bind(studio)
            .fetch_all(&s.db)
            .await?;
    let count = |id: &str| counts.iter().find(|(t, _)| t.as_deref() == Some(id)).map_or(0, |(_, n)| *n);
    let mut out: Vec<TemplateOut> = custom
        .into_iter()
        .map(|(id, t)| TemplateOut { id: id.to_string(), builtin: false, is_default: false, projects: count(&id.to_string()), template: t.0 })
        .collect();
    for (id, t) in templates::builtin() {
        out.push(TemplateOut { id: id.into(), builtin: true, is_default: false, projects: count(id), template: t });
    }
    let (default,): (Option<String>,) = sqlx::query_as("SELECT default_template FROM studios WHERE id = $1")
        .bind(studio)
        .fetch_one(&s.db)
        .await?;
    let i = default.and_then(|d| out.iter().position(|t| t.id == d)).unwrap_or(out.iter().position(|t| t.builtin).unwrap_or(0));
    if let Some(t) = out.get_mut(i) {
        t.is_default = true;
    }
    out.sort_by_key(|t| !t.is_default);
    Ok(out)
}

async fn list(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>) -> ApiResult<Json<Vec<TemplateOut>>> {
    auth.check_studio(studio)?;
    list_all(&s, studio).await.map(Json)
}

/// Process à lancer pour un projet : intégré (par identifiant) ou du studio.
pub async fn resolve(s: &AppState, studio: Uuid, id: &str) -> ApiResult<ProcessTemplate> {
    if let Some((_, t)) = templates::builtin().into_iter().find(|(b, _)| *b == id) {
        return Ok(t);
    }
    let uuid: Uuid = id.parse().map_err(|_| ApiError::BadRequest(format!("process inconnu : {id}")))?;
    let row: Option<(sqlx::types::Json<ProcessTemplate>,)> =
        sqlx::query_as("SELECT definition FROM process_templates WHERE id = $1 AND studio_id = $2")
            .bind(uuid)
            .bind(studio)
            .fetch_optional(&s.db)
            .await?;
    row.map(|r| r.0.0).ok_or_else(|| ApiError::BadRequest(format!("process inconnu : {id}")))
}

fn check_forms(t: &ProcessTemplate) -> ApiResult<()> {
    let forms = templates::builtin_forms();
    for st in &t.steps {
        if let Some(f) = &st.form {
            if !forms.iter().any(|(id, _)| id == f) {
                return Err(ApiError::BadRequest(format!("questionnaire inconnu sur « {} »", st.title)));
            }
        }
    }
    Ok(())
}

fn blank() -> ProcessTemplate {
    ProcessTemplate {
        name: "Nouveau process".into(),
        stages: vec!["Découverte".into(), "Production".into(), "Livraison".into()],
        steps: vec![],
    }
}

#[derive(Deserialize)]
struct NewTemplate {
    /// Process à dupliquer (intégré ou du studio) ; absent = process vide.
    from: Option<String>,
}

async fn create(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(v): Json<NewTemplate>,
) -> ApiResult<Json<TemplateOut>> {
    auth.check_studio(studio)?;
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM process_templates WHERE studio_id = $1")
        .bind(studio)
        .fetch_one(&s.db)
        .await?;
    if n >= 50 {
        return Err(ApiError::BadRequest("50 process au plus".into()));
    }
    let mut t = match v.from.as_deref() {
        Some(from) => {
            let mut t = resolve(&s, studio, from).await?;
            t.name = format!("{} (copie)", t.name);
            t
        }
        None => blank(),
    };
    t.name = t.name.chars().take(80).collect();
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO process_templates (id, studio_id, definition) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(studio)
        .bind(sqlx::types::Json(&t))
        .execute(&s.db)
        .await?;
    Ok(Json(TemplateOut { id: id.to_string(), builtin: false, is_default: false, projects: 0, template: t }))
}

async fn update(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, String)>,
    Json(mut t): Json<ProcessTemplate>,
) -> ApiResult<Json<TemplateOut>> {
    auth.check_studio(studio)?;
    let uuid: Uuid = id.parse().map_err(|_| ApiError::Conflict("un process intégré ne se modifie pas : dupliquez-le".into()))?;
    t.name = t.name.trim().chars().take(80).collect();
    for st in &mut t.stages {
        *st = st.trim().chars().take(60).collect();
    }
    for st in &mut t.steps {
        st.title = st.title.trim().chars().take(120).collect();
        st.stage = st.stage.trim().chars().take(60).collect();
    }
    t.validate_editable().map_err(|e| ApiError::BadRequest(e.to_string()))?;
    check_forms(&t)?;
    let row: Option<(bool,)> = sqlx::query_as(
        "UPDATE process_templates SET definition = $3, updated_at = now() WHERE id = $1 AND studio_id = $2
         RETURNING (SELECT default_template FROM studios WHERE id = $2) IS NOT DISTINCT FROM $1::text",
    )
    .bind(uuid)
    .bind(studio)
    .bind(sqlx::types::Json(&t))
    .fetch_optional(&s.db)
    .await?;
    let (is_default,) = row.ok_or(ApiError::NotFound)?;
    let (projects,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM projects WHERE studio_id = $1 AND template_id = $2")
        .bind(studio)
        .bind(&id)
        .fetch_one(&s.db)
        .await?;
    Ok(Json(TemplateOut { id, builtin: false, is_default, projects, template: t }))
}

async fn remove(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, String)>) -> ApiResult<Json<Vec<TemplateOut>>> {
    auth.check_studio(studio)?;
    let uuid: Uuid = id.parse().map_err(|_| ApiError::Conflict("un process intégré ne se supprime pas".into()))?;
    let gone = sqlx::query("DELETE FROM process_templates WHERE id = $1 AND studio_id = $2")
        .bind(uuid)
        .bind(studio)
        .execute(&s.db)
        .await?;
    if gone.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    sqlx::query("UPDATE studios SET default_template = NULL WHERE id = $1 AND default_template = $2")
        .bind(studio)
        .bind(&id)
        .execute(&s.db)
        .await?;
    list_all(&s, studio).await.map(Json)
}

/// Process proposé par défaut au lancement d'un projet.
async fn make_default(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, String)>) -> ApiResult<Json<Vec<TemplateOut>>> {
    auth.check_studio(studio)?;
    resolve(&s, studio, &id).await.map_err(|_| ApiError::NotFound)?;
    sqlx::query("UPDATE studios SET default_template = $2 WHERE id = $1")
        .bind(studio)
        .bind(&id)
        .execute(&s.db)
        .await?;
    list_all(&s, studio).await.map(Json)
}
