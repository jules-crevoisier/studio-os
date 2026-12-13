//! Tâches et agenda du studio, avec abonnement iCal.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::header,
    response::IntoResponse,
    routing::{get, put},
};
use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use studio_core::{
    calendar::{self, IcalEvent},
    process::{Audience, ProcessTemplate, StepStatus},
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::MemberSession,
    error::{ApiError, ApiResult},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/studios/{studio}/members", get(list_members))
        .route("/api/studios/{studio}/tasks", get(list_tasks).post(create_task))
        .route("/api/studios/{studio}/tasks/{id}", put(update_task).delete(delete_task))
        .route("/api/studios/{studio}/agenda", get(agenda))
        .route("/api/studios/{studio}/events", axum::routing::post(create_event))
        .route("/api/studios/{studio}/events/{id}", put(update_event).delete(delete_event))
        .route("/api/studios/{studio}/ical", get(ical_link))
        .route("/api/ical/{token}", get(ical_feed))
}

#[derive(Serialize, sqlx::FromRow)]
struct Member {
    id: Uuid,
    name: String,
    email: String,
    role: String,
}

async fn list_members(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>) -> ApiResult<Json<Vec<Member>>> {
    auth.check_studio(studio)?;
    Ok(Json(
        sqlx::query_as("SELECT id, name, email, role FROM members WHERE studio_id = $1 ORDER BY created_at")
            .bind(studio)
            .fetch_all(&s.db)
            .await?,
    ))
}

/// Le client, le projet, le parent et l'assigné doivent tous appartenir au studio.
async fn check_refs(
    s: &AppState,
    studio: Uuid,
    client: Option<Uuid>,
    project: Option<Uuid>,
    parent: Option<Uuid>,
    assignee: Option<Uuid>,
) -> ApiResult<()> {
    let checks: [(&str, Option<Uuid>); 4] = [
        ("SELECT id FROM clients WHERE id = $1 AND studio_id = $2", client),
        ("SELECT id FROM projects WHERE id = $1 AND studio_id = $2", project),
        ("SELECT id FROM tasks WHERE id = $1 AND studio_id = $2", parent),
        ("SELECT id FROM members WHERE id = $1 AND studio_id = $2", assignee),
    ];
    for (sql, id) in checks {
        if let Some(id) = id {
            sqlx::query_as::<_, (Uuid,)>(sqlx::AssertSqlSafe(sql.to_string()))
                .bind(id)
                .bind(studio)
                .fetch_optional(&s.db)
                .await?
                .ok_or_else(|| ApiError::BadRequest("référence inconnue".into()))?;
        }
    }
    Ok(())
}

// ---------- Tâches ----------

#[derive(Serialize, sqlx::FromRow)]
struct Task {
    id: Uuid,
    client_id: Option<Uuid>,
    project_id: Option<Uuid>,
    parent_id: Option<Uuid>,
    title: String,
    notes: String,
    status: String,
    due_date: Option<NaiveDate>,
    assignee_id: Option<Uuid>,
    position: f64,
    done_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

const TASK_COLS: &str = "id, client_id, project_id, parent_id, title, notes, status, due_date, assignee_id, position, done_at, created_at";

/// Étape « studio » ouverte d'un projet : elle apparaît comme une tâche.
#[derive(Serialize)]
struct ProcessTask {
    project_id: Uuid,
    project_name: String,
    client_id: Uuid,
    step_key: String,
    title: String,
    stage: String,
    status: StepStatus,
}

#[derive(Serialize)]
struct TaskList {
    tasks: Vec<Task>,
    process: Vec<ProcessTask>,
}

#[derive(Deserialize)]
struct TaskQuery {
    client: Option<Uuid>,
}

async fn process_tasks(s: &AppState, studio: Uuid, client: Option<Uuid>) -> ApiResult<Vec<ProcessTask>> {
    let projects: Vec<(Uuid, String, Uuid, serde_json::Value)> = sqlx::query_as(
        "SELECT DISTINCT p.id, p.name, p.client_id, p.process FROM projects p
         JOIN project_steps s ON s.project_id = p.id AND s.status IN ('ready', 'in_progress')
         WHERE p.studio_id = $1 AND ($2::uuid IS NULL OR p.client_id = $2)",
    )
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?;
    let mut out = Vec::new();
    for (pid, pname, cid, process) in projects {
        let template: ProcessTemplate = serde_json::from_value(process)?;
        let open: Vec<(String, String)> = sqlx::query_as(
            "SELECT key, status FROM project_steps WHERE project_id = $1 AND status IN ('ready', 'in_progress') ORDER BY position",
        )
        .bind(pid)
        .fetch_all(&s.db)
        .await?;
        for (key, status) in open {
            let Some(t) = template.steps.iter().find(|t| t.key == key) else { continue };
            if t.audience != Audience::Studio {
                continue;
            }
            out.push(ProcessTask {
                project_id: pid,
                project_name: pname.clone(),
                client_id: cid,
                title: t.title.clone(),
                stage: t.stage.clone(),
                status: StepStatus::parse(&status).unwrap_or(StepStatus::Ready),
                step_key: key,
            });
        }
    }
    Ok(out)
}

async fn list_tasks(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Query(q): Query<TaskQuery>,
) -> ApiResult<Json<TaskList>> {
    auth.check_studio(studio)?;
    let tasks = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {TASK_COLS} FROM tasks WHERE studio_id = $1 AND ($2::uuid IS NULL OR client_id = $2)
         ORDER BY status = 'done', due_date NULLS LAST, position, created_at"
    )))
    .bind(studio)
    .bind(q.client)
    .fetch_all(&s.db)
    .await?;
    let process = process_tasks(&s, studio, q.client).await?;
    Ok(Json(TaskList { tasks, process }))
}

#[derive(Deserialize)]
struct TaskInput {
    title: String,
    #[serde(default)]
    notes: String,
    #[serde(default = "todo")]
    status: String,
    due_date: Option<NaiveDate>,
    client_id: Option<Uuid>,
    project_id: Option<Uuid>,
    parent_id: Option<Uuid>,
    assignee_id: Option<Uuid>,
    position: Option<f64>,
}

fn todo() -> String {
    "todo".into()
}

fn check_task(v: &TaskInput) -> ApiResult<()> {
    if v.title.trim().is_empty() || v.title.chars().count() > 300 {
        return Err(ApiError::BadRequest("titre de tâche vide ou trop long".into()));
    }
    if v.notes.chars().count() > 20_000 {
        return Err(ApiError::BadRequest("notes trop longues".into()));
    }
    if !matches!(v.status.as_str(), "todo" | "doing" | "done") {
        return Err(ApiError::BadRequest("statut invalide".into()));
    }
    Ok(())
}

async fn load_task(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<Task> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {TASK_COLS} FROM tasks WHERE id = $1 AND studio_id = $2")))
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn create_task(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(v): Json<TaskInput>,
) -> ApiResult<Json<Task>> {
    auth.check_studio(studio)?;
    check_task(&v)?;
    check_refs(&s, studio, v.client_id, v.project_id, v.parent_id, v.assignee_id).await?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO tasks (id, studio_id, client_id, project_id, parent_id, title, notes, status, due_date, assignee_id, position, done_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
                 COALESCE($11, (SELECT COALESCE(max(position), 0) + 1 FROM tasks WHERE studio_id = $2)),
                 CASE WHEN $8 = 'done' THEN now() END)",
    )
    .bind(id)
    .bind(studio)
    .bind(v.client_id)
    .bind(v.project_id)
    .bind(v.parent_id)
    .bind(v.title.trim())
    .bind(&v.notes)
    .bind(&v.status)
    .bind(v.due_date)
    // Sans assigné précisé, la tâche revient à celui qui la crée.
    .bind(v.assignee_id.unwrap_or(auth.0.subject_id))
    .bind(v.position)
    .execute(&s.db)
    .await?;
    load_task(&s, studio, id).await.map(Json)
}

async fn update_task(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<TaskInput>,
) -> ApiResult<Json<Task>> {
    auth.check_studio(studio)?;
    check_task(&v)?;
    if v.parent_id == Some(id) {
        return Err(ApiError::BadRequest("une tâche ne peut pas être sa propre sous-tâche".into()));
    }
    check_refs(&s, studio, v.client_id, v.project_id, v.parent_id, v.assignee_id).await?;
    let r = sqlx::query(
        "UPDATE tasks SET title = $3, notes = $4, status = $5, due_date = $6, client_id = $7, project_id = $8,
                parent_id = $9, assignee_id = $10, position = COALESCE($11, position),
                done_at = CASE WHEN $5 = 'done' THEN COALESCE(done_at, now()) END, updated_at = now()
         WHERE id = $1 AND studio_id = $2",
    )
    .bind(id)
    .bind(studio)
    .bind(v.title.trim())
    .bind(&v.notes)
    .bind(&v.status)
    .bind(v.due_date)
    .bind(v.client_id)
    .bind(v.project_id)
    .bind(v.parent_id)
    .bind(v.assignee_id)
    .bind(v.position)
    .execute(&s.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    load_task(&s, studio, id).await.map(Json)
}

async fn delete_task(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<serde_json::Value>> {
    auth.check_studio(studio)?;
    let r = sqlx::query("DELETE FROM tasks WHERE id = $1 AND studio_id = $2").bind(id).bind(studio).execute(&s.db).await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(serde_json::json!({ "deleted": true })))
}

// ---------- Agenda ----------

#[derive(Serialize, sqlx::FromRow, Clone)]
pub struct Event {
    pub id: Uuid,
    pub client_id: Option<Uuid>,
    pub project_id: Option<Uuid>,
    pub title: String,
    pub kind: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    pub location: Option<String>,
    pub notes: String,
}

const EVENT_COLS: &str = "id, client_id, project_id, title, kind, starts_at, ends_at, all_day, location, notes";

/// Élément d'agenda déduit du reste de l'app (échéances), en lecture seule.
#[derive(Serialize)]
struct Marker {
    /// `task`, `invoice`, `project_end` ou `phase`.
    kind: &'static str,
    title: String,
    date: NaiveDate,
    client_id: Option<Uuid>,
    /// Lien interne vers l'objet.
    target: String,
}

#[derive(Serialize)]
struct Agenda {
    events: Vec<Event>,
    markers: Vec<Marker>,
}

#[derive(Deserialize)]
struct Range {
    from: NaiveDate,
    to: NaiveDate,
}

fn day_start(d: NaiveDate) -> DateTime<Utc> {
    Utc.from_utc_datetime(&d.and_hms_opt(0, 0, 0).unwrap_or_default())
}

async fn markers(s: &AppState, studio: Uuid, from: NaiveDate, to: NaiveDate) -> ApiResult<Vec<Marker>> {
    let mut out = Vec::new();
    let tasks: Vec<(Uuid, String, NaiveDate, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, title, due_date, client_id FROM tasks
         WHERE studio_id = $1 AND status <> 'done' AND due_date BETWEEN $2 AND $3",
    )
    .bind(studio)
    .bind(from)
    .bind(to)
    .fetch_all(&s.db)
    .await?;
    out.extend(tasks.into_iter().map(|(id, title, date, client_id)| Marker {
        kind: "task",
        title,
        date,
        client_id,
        target: format!("/taches?t={id}"),
    }));
    let invoices: Vec<(Option<String>, NaiveDate, Uuid, Uuid)> = sqlx::query_as(
        "SELECT number, due_date, client_id, id FROM invoices
         WHERE studio_id = $1 AND status = 'sent' AND due_date BETWEEN $2 AND $3",
    )
    .bind(studio)
    .bind(from)
    .bind(to)
    .fetch_all(&s.db)
    .await?;
    out.extend(invoices.into_iter().map(|(number, date, client_id, id)| Marker {
        kind: "invoice",
        title: format!("Échéance facture {}", number.unwrap_or_default()),
        date,
        client_id: Some(client_id),
        target: format!("/clients/{client_id}/factures/{id}"),
    }));
    let projects: Vec<(String, NaiveDate, Uuid)> = sqlx::query_as(
        "SELECT name, end_date, client_id FROM projects WHERE studio_id = $1 AND end_date BETWEEN $2 AND $3",
    )
    .bind(studio)
    .bind(from)
    .bind(to)
    .fetch_all(&s.db)
    .await?;
    out.extend(projects.into_iter().map(|(name, date, client_id)| Marker {
        kind: "project_end",
        title: format!("Livraison · {name}"),
        date,
        client_id: Some(client_id),
        target: format!("/clients/{client_id}"),
    }));
    Ok(out)
}

async fn agenda(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Query(r): Query<Range>,
) -> ApiResult<Json<Agenda>> {
    auth.check_studio(studio)?;
    if r.to < r.from || (r.to - r.from).num_days() > 400 {
        return Err(ApiError::BadRequest("période invalide".into()));
    }
    let events = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {EVENT_COLS} FROM events WHERE studio_id = $1 AND starts_at < $3 AND ends_at >= $2 ORDER BY starts_at"
    )))
    .bind(studio)
    .bind(day_start(r.from))
    .bind(day_start(r.to) + Duration::days(1))
    .fetch_all(&s.db)
    .await?;
    let markers = markers(&s, studio, r.from, r.to).await?;
    Ok(Json(Agenda { events, markers }))
}

#[derive(Deserialize)]
struct EventInput {
    title: String,
    kind: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    #[serde(default)]
    all_day: bool,
    client_id: Option<Uuid>,
    project_id: Option<Uuid>,
    location: Option<String>,
    #[serde(default)]
    notes: String,
}

fn check_event(v: &EventInput) -> ApiResult<()> {
    if v.title.trim().is_empty() || v.title.chars().count() > 200 {
        return Err(ApiError::BadRequest("titre vide ou trop long".into()));
    }
    if !matches!(v.kind.as_str(), "call" | "deadline" | "milestone" | "other") {
        return Err(ApiError::BadRequest("type d'événement invalide".into()));
    }
    if v.ends_at < v.starts_at {
        return Err(ApiError::BadRequest("la fin précède le début".into()));
    }
    if (v.ends_at - v.starts_at).num_days() > 60 {
        return Err(ApiError::BadRequest("événement trop long".into()));
    }
    Ok(())
}

async fn load_event(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<Event> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {EVENT_COLS} FROM events WHERE id = $1 AND studio_id = $2")))
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn create_event(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>, Json(v): Json<EventInput>) -> ApiResult<Json<Event>> {
    auth.check_studio(studio)?;
    check_event(&v)?;
    check_refs(&s, studio, v.client_id, v.project_id, None, None).await?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO events (id, studio_id, client_id, project_id, title, kind, starts_at, ends_at, all_day, location, notes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(id)
    .bind(studio)
    .bind(v.client_id)
    .bind(v.project_id)
    .bind(v.title.trim())
    .bind(&v.kind)
    .bind(v.starts_at)
    .bind(v.ends_at)
    .bind(v.all_day)
    .bind(v.location.as_deref().map(str::trim).filter(|l| !l.is_empty()))
    .bind(&v.notes)
    .execute(&s.db)
    .await?;
    load_event(&s, studio, id).await.map(Json)
}

async fn update_event(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<EventInput>,
) -> ApiResult<Json<Event>> {
    auth.check_studio(studio)?;
    check_event(&v)?;
    check_refs(&s, studio, v.client_id, v.project_id, None, None).await?;
    let r = sqlx::query(
        "UPDATE events SET title = $3, kind = $4, starts_at = $5, ends_at = $6, all_day = $7, client_id = $8,
                project_id = $9, location = $10, notes = $11
         WHERE id = $1 AND studio_id = $2",
    )
    .bind(id)
    .bind(studio)
    .bind(v.title.trim())
    .bind(&v.kind)
    .bind(v.starts_at)
    .bind(v.ends_at)
    .bind(v.all_day)
    .bind(v.client_id)
    .bind(v.project_id)
    .bind(v.location.as_deref().map(str::trim).filter(|l| !l.is_empty()))
    .bind(&v.notes)
    .execute(&s.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    load_event(&s, studio, id).await.map(Json)
}

async fn delete_event(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<serde_json::Value>> {
    auth.check_studio(studio)?;
    let r = sqlx::query("DELETE FROM events WHERE id = $1 AND studio_id = $2").bind(id).bind(studio).execute(&s.db).await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(serde_json::json!({ "deleted": true })))
}

/// Prochains rendez-vous d'un client (pour son espace).
pub async fn upcoming_for_client(s: &AppState, studio: Uuid, client: Uuid) -> ApiResult<Vec<Event>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {EVENT_COLS} FROM events WHERE studio_id = $1 AND client_id = $2 AND ends_at >= now()
         ORDER BY starts_at LIMIT 5"
    )))
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?)
}

// ---------- iCal ----------

/// Lien d'abonnement à l'agenda (créé au premier appel).
async fn ical_link(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>) -> ApiResult<Json<serde_json::Value>> {
    auth.check_studio(studio)?;
    let bytes: [u8; 24] = rand::rng().random();
    let (token,): (String,) = sqlx::query_as(
        "UPDATE studios SET ical_token = COALESCE(ical_token, $2) WHERE id = $1 RETURNING ical_token",
    )
    .bind(studio)
    .bind(hex::encode(bytes))
    .fetch_one(&s.db)
    .await?;
    Ok(Json(serde_json::json!({ "path": format!("/api/ical/{token}") })))
}

async fn ical_feed(State(s): State<AppState>, Path(token): Path<String>) -> ApiResult<impl IntoResponse> {
    let token = token.trim_end_matches(".ics");
    if token.len() != 48 {
        return Err(ApiError::NotFound);
    }
    let (studio, name): (Uuid, String) = sqlx::query_as("SELECT id, name FROM studios WHERE ical_token = $1")
        .bind(token)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let today = Utc::now().date_naive();
    let from = today - Duration::days(60);
    let to = today + Duration::days(365);
    let events: Vec<Event> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {EVENT_COLS} FROM events WHERE studio_id = $1 AND ends_at >= $2 ORDER BY starts_at LIMIT 2000"
    )))
    .bind(studio)
    .bind(day_start(from))
    .fetch_all(&s.db)
    .await?;
    let marks = markers(&s, studio, from, to).await?;
    let mut items: Vec<IcalEvent> = events
        .iter()
        .map(|e| IcalEvent {
            uid: format!("{}@studio-os", e.id),
            title: &e.title,
            description: &e.notes,
            location: e.location.as_deref(),
            start: e.starts_at,
            end: e.ends_at,
            all_day: e.all_day,
        })
        .collect();
    for (i, m) in marks.iter().enumerate() {
        items.push(IcalEvent {
            uid: format!("{}-{}-{i}@studio-os", m.kind, m.date),
            title: &m.title,
            description: "",
            location: None,
            start: day_start(m.date),
            end: day_start(m.date),
            all_day: true,
        });
    }
    let body = calendar::ical(&name, &items, Utc::now());
    Ok(([(header::CONTENT_TYPE, "text/calendar; charset=utf-8")], body))
}

