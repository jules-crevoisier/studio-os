//! Espace client (« room ») : ce que le client voit de ses projets, ses
//! validations d'étapes et la discussion avec le studio. Le studio peut
//! afficher exactement la même vue (« voir comme le client »).

use axum::{
    Json, Router,
    extract::{FromRef, FromRequestParts, Path, State},
    http::request::Parts,
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use studio_core::process::{Audience, ProcessTemplate, StepKind, StepStatus};
use uuid::Uuid;

use crate::{
    AppState,
    auth::{Kind, MemberSession, Session},
    error::{ApiError, ApiResult},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/public/studios/{slug}", get(public_studio))
        .route("/api/room", get(my_room))
        .route("/api/room/welcome", post(dismiss_welcome))
        .route("/api/room/projects/{project}/steps/{key}/review", post(review_step))
        .route("/api/room/messages", get(my_messages).post(post_my_message))
        .route("/api/studios/{studio}/clients/{client}/room", get(preview_room))
        .route(
            "/api/studios/{studio}/clients/{client}/messages",
            get(studio_messages).post(post_studio_message),
        )
        .route("/api/studios/{studio}/projects/{project}/reviews", get(project_reviews))
}

/// Session d'un client. Refuse les membres du studio.
pub struct ClientSession(pub Session);

impl<S> FromRequestParts<S> for ClientSession
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let s = Session::from_request_parts(parts, state).await?;
        if s.kind != Kind::Client {
            return Err(ApiError::Forbidden);
        }
        Ok(ClientSession(s))
    }
}

// ---------- Page de connexion ----------

#[derive(Serialize, sqlx::FromRow)]
struct PublicStudio {
    name: String,
    slug: String,
}

/// Nom du studio pour la page de connexion de son espace client.
async fn public_studio(State(s): State<AppState>, Path(slug): Path<String>) -> ApiResult<Json<PublicStudio>> {
    sqlx::query_as("SELECT name, slug FROM studios WHERE slug = $1")
        .bind(slug.trim().to_lowercase())
        .fetch_optional(&s.db)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

// ---------- Contenu de l'espace ----------

#[derive(Serialize)]
struct Room {
    studio: PublicStudio,
    client: RoomClient,
    welcome: Welcome,
    projects: Vec<RoomProject>,
    contracts: Vec<RoomContract>,
    invoices: Vec<RoomInvoice>,
    boards: Vec<crate::boards::BoardSummary>,
    /// Le Brand Hub du client est publié.
    brand_hub: bool,
    /// Prochains rendez-vous avec le studio.
    events: Vec<crate::work::Event>,
}

#[derive(Serialize, sqlx::FromRow)]
struct RoomClient {
    id: Uuid,
    name: String,
    color: String,
}

#[derive(Serialize)]
struct Welcome {
    title: String,
    body: String,
    /// Première visite : la carte d'accueil n'a pas encore été fermée.
    show: bool,
}

#[derive(Serialize)]
struct RoomProject {
    id: Uuid,
    name: String,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    phases: Vec<RoomPhase>,
    steps: Vec<RoomStep>,
}

#[derive(Serialize)]
struct RoomPhase {
    name: String,
    /// `done`, `current` ou `upcoming`.
    state: &'static str,
    total: usize,
    done: usize,
}

#[derive(Serialize)]
struct RoomStep {
    key: String,
    title: String,
    stage: String,
    kind: StepKind,
    audience: Audience,
    status: StepStatus,
    finished_at: Option<DateTime<Utc>>,
    action: Option<Action>,
    last_review: Option<Review>,
}

/// Ce que le client peut faire sur une étape ouverte.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Action {
    /// Remplir le questionnaire `/f/{token}`.
    Form { token: String },
    /// Signer le contrat `/c/{token}`.
    Contract { token: String },
    /// Régler la facture `/i/{token}`.
    Invoice { token: String },
    /// Valider ou demander des modifications.
    Review,
    /// Choisir une direction sur le board partagé.
    Board { id: Uuid },
    /// Le studio prépare le document : rien à faire pour l'instant.
    Waiting,
}

#[derive(Serialize, sqlx::FromRow, Clone)]
struct Review {
    step_key: String,
    decision: String,
    comment: String,
    author_name: String,
    created_at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow)]
struct RoomContract {
    id: Uuid,
    title: String,
    status: String,
    version: i32,
    token: String,
    client_signed_at: Option<DateTime<Utc>>,
}

#[derive(Serialize, sqlx::FromRow)]
struct RoomInvoice {
    id: Uuid,
    number: Option<String>,
    due_date: NaiveDate,
    total: i64,
    currency: String,
    status: String,
    token: String,
    paid: i64,
}

/// Étapes que le client valide lui-même depuis son espace.
fn reviewable(kind: StepKind) -> bool {
    matches!(
        kind,
        StepKind::Proposal
            | StepKind::Onboarding
            | StepKind::Approval
            | StepKind::Review
            | StepKind::Delivery
            | StepKind::Document
    )
}

const DEFAULT_WELCOME_BODY: &str = "Tout votre projet est réuni ici : les étapes en cours, ce que nous attendons de vous, vos documents et vos factures. Une question ? Écrivez-nous depuis la discussion, à droite.";

async fn load_room(s: &AppState, studio: Uuid, client: Uuid) -> ApiResult<Room> {
    let (studio_name, slug, welcome_title, welcome_body): (String, String, Option<String>, Option<String>) =
        sqlx::query_as("SELECT name, slug, welcome_title, welcome_body FROM studios WHERE id = $1")
            .bind(studio)
            .fetch_one(&s.db)
            .await?;
    let (id, name, color, welcomed_at): (Uuid, String, String, Option<DateTime<Utc>>) =
        sqlx::query_as("SELECT id, name, color, welcomed_at FROM clients WHERE id = $1 AND studio_id = $2")
            .bind(client)
            .bind(studio)
            .fetch_optional(&s.db)
            .await?
            .ok_or(ApiError::NotFound)?;
    let first_name = name.split_whitespace().next().unwrap_or(&name).to_string();

    let rows: Vec<(Uuid, String, serde_json::Value, Option<NaiveDate>, Option<NaiveDate>)> = sqlx::query_as(
        "SELECT id, name, process, start_date, end_date FROM projects
         WHERE studio_id = $1 AND client_id = $2 ORDER BY created_at",
    )
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?;
    let mut projects = Vec::with_capacity(rows.len());
    for (pid, pname, process, start_date, end_date) in rows {
        projects.push(load_project(s, pid, pname, process, start_date, end_date).await?);
    }

    let contracts = sqlx::query_as(
        "SELECT id, title, status, version, token, client_signed_at FROM contracts
         WHERE studio_id = $1 AND client_id = $2 AND status <> 'draft' ORDER BY created_at DESC",
    )
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?;
    let invoices = sqlx::query_as(
        "SELECT id, number, due_date, total, currency, status, token,
                COALESCE((SELECT SUM(p.amount) FROM invoice_payments p WHERE p.invoice_id = invoices.id), 0)::BIGINT AS paid
         FROM invoices WHERE studio_id = $1 AND client_id = $2 AND status <> 'draft' ORDER BY issue_date DESC, number DESC",
    )
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?;

    let boards = crate::boards::shared_with(s, studio, client).await?;

    let brand_hub = crate::brandhub::published_for(s, studio, client).await?;

    let events = crate::work::upcoming_for_client(s, studio, client).await?;

    Ok(Room {
        events,
        brand_hub,
        boards,
        welcome: Welcome {
            title: welcome_title.unwrap_or_else(|| format!("Bienvenue, {first_name}")),
            body: welcome_body.unwrap_or_else(|| DEFAULT_WELCOME_BODY.into()),
            show: welcomed_at.is_none(),
        },
        studio: PublicStudio { name: studio_name, slug },
        client: RoomClient { id, name, color },
        projects,
        contracts,
        invoices,
    })
}

async fn load_project(
    s: &AppState,
    id: Uuid,
    name: String,
    process: serde_json::Value,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
) -> ApiResult<RoomProject> {
    let template: ProcessTemplate = serde_json::from_value(process)?;
    let rows: Vec<(String, String, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT key, status, finished_at FROM project_steps WHERE project_id = $1 ORDER BY position",
    )
    .bind(id)
    .fetch_all(&s.db)
    .await?;
    let forms: Vec<(String, String)> =
        sqlx::query_as("SELECT step_key, token FROM form_requests WHERE project_id = $1")
            .bind(id)
            .fetch_all(&s.db)
            .await?;
    let contract: Option<(String,)> = sqlx::query_as(
        "SELECT token FROM contracts WHERE project_id = $1 AND status = 'sent' ORDER BY version DESC LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&s.db)
    .await?;
    let invoice: Option<(String,)> = sqlx::query_as(
        "SELECT token FROM invoices WHERE project_id = $1 AND status = 'sent' ORDER BY issue_date, number LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&s.db)
    .await?;
    let board: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM boards WHERE project_id = $1 AND status = 'shared' AND chosen_direction IS NULL
         ORDER BY updated_at DESC LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&s.db)
    .await?;
    let reviews: Vec<Review> = sqlx::query_as(
        "SELECT DISTINCT ON (step_key) step_key, decision, comment, author_name, created_at
         FROM step_reviews WHERE project_id = $1 ORDER BY step_key, created_at DESC",
    )
    .bind(id)
    .fetch_all(&s.db)
    .await?;

    let mut steps = Vec::new();
    for (key, status, finished_at) in rows {
        let Some(t) = template.steps.iter().find(|t| t.key == key) else { continue };
        let Some(status) = StepStatus::parse(&status) else { continue };
        // Les tâches internes du studio (relances, suivis) restent privées.
        if t.kind == StepKind::Task || status == StepStatus::Skipped {
            continue;
        }
        let open = matches!(status, StepStatus::Ready | StepStatus::InProgress);
        let action = (open && t.audience == Audience::Client).then(|| match t.kind {
            StepKind::Form => forms
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, token)| Action::Form { token: token.clone() })
                .unwrap_or(Action::Waiting),
            StepKind::Contract => contract
                .as_ref()
                .map(|(token,)| Action::Contract { token: token.clone() })
                .unwrap_or(Action::Waiting),
            StepKind::Invoice => invoice
                .as_ref()
                .map(|(token,)| Action::Invoice { token: token.clone() })
                .unwrap_or(Action::Waiting),
            StepKind::Moodboard => board.map(|(id,)| Action::Board { id }).unwrap_or(Action::Waiting),
            k if reviewable(k) => Action::Review,
            _ => Action::Waiting,
        });
        steps.push(RoomStep {
            last_review: reviews.iter().find(|r| r.step_key == key).cloned(),
            title: t.title.clone(),
            stage: t.stage.clone(),
            kind: t.kind,
            audience: t.audience,
            status,
            finished_at,
            action,
            key,
        });
    }

    let mut current_seen = false;
    let phases = template
        .stages
        .iter()
        .map(|stage| {
            let in_stage: Vec<&RoomStep> = steps.iter().filter(|x| &x.stage == stage).collect();
            let done = in_stage.iter().filter(|x| x.status.is_finished()).count();
            let state = if done == in_stage.len() {
                "done"
            } else if !current_seen {
                current_seen = true;
                "current"
            } else {
                "upcoming"
            };
            RoomPhase { name: stage.clone(), state, total: in_stage.len(), done }
        })
        .collect();

    Ok(RoomProject { id, name, start_date, end_date, phases, steps })
}

async fn my_room(State(s): State<AppState>, ClientSession(c): ClientSession) -> ApiResult<Json<Room>> {
    sqlx::query("UPDATE clients SET last_seen_at = now() WHERE id = $1")
        .bind(c.subject_id)
        .execute(&s.db)
        .await?;
    load_room(&s, c.studio_id, c.subject_id).await.map(Json)
}

async fn preview_room(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, client)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Room>> {
    auth.check_studio(studio)?;
    load_room(&s, studio, client).await.map(Json)
}

async fn dismiss_welcome(State(s): State<AppState>, ClientSession(c): ClientSession) -> ApiResult<Json<serde_json::Value>> {
    sqlx::query("UPDATE clients SET welcomed_at = now() WHERE id = $1 AND welcomed_at IS NULL")
        .bind(c.subject_id)
        .execute(&s.db)
        .await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

// ---------- Validation d'une étape par le client ----------

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Decision {
    Approved,
    Changes,
}

#[derive(Deserialize)]
struct ReviewInput {
    decision: Decision,
    #[serde(default)]
    comment: String,
}

async fn review_step(
    State(s): State<AppState>,
    ClientSession(c): ClientSession,
    Path((project, key)): Path<(Uuid, String)>,
    Json(input): Json<ReviewInput>,
) -> ApiResult<Json<Room>> {
    let comment = input.comment.trim();
    if comment.chars().count() > 4000 {
        return Err(ApiError::BadRequest("commentaire trop long".into()));
    }
    if matches!(input.decision, Decision::Changes) && comment.is_empty() {
        return Err(ApiError::BadRequest("dites-nous ce que vous souhaitez changer".into()));
    }
    let mut tx = s.db.begin().await?;
    let (process,): (serde_json::Value,) = sqlx::query_as(
        "SELECT process FROM projects WHERE id = $1 AND studio_id = $2 AND client_id = $3 FOR UPDATE",
    )
    .bind(project)
    .bind(c.studio_id)
    .bind(c.subject_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let template: ProcessTemplate = serde_json::from_value(process)?;
    let step = template.steps.iter().find(|t| t.key == key).ok_or(ApiError::NotFound)?;
    if step.audience != Audience::Client || !reviewable(step.kind) {
        return Err(ApiError::BadRequest("cette étape ne se valide pas ici".into()));
    }
    let (status,): (String,) = sqlx::query_as("SELECT status FROM project_steps WHERE project_id = $1 AND key = $2")
        .bind(project)
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
    if !matches!(StepStatus::parse(&status), Some(StepStatus::Ready | StepStatus::InProgress)) {
        return Err(ApiError::Conflict("cette étape n'attend pas de réponse".into()));
    }
    let (client_name,): (String,) = sqlx::query_as("SELECT name FROM clients WHERE id = $1")
        .bind(c.subject_id)
        .fetch_one(&mut *tx)
        .await?;

    let (decision, chat) = match input.decision {
        Decision::Approved => {
            crate::steps::complete_step(&mut tx, project, &key).await?;
            let mut m = format!("✓ « {} » validé.", step.title);
            if !comment.is_empty() {
                m.push_str(&format!("\n{comment}"));
            }
            ("approved", m)
        }
        Decision::Changes => {
            sqlx::query("UPDATE project_steps SET status = 'in_progress', updated_at = now() WHERE project_id = $1 AND key = $2")
                .bind(project)
                .bind(&key)
                .execute(&mut *tx)
                .await?;
            ("changes", format!("↺ Modifications demandées sur « {} » :\n{comment}", step.title))
        }
    };
    sqlx::query(
        "INSERT INTO step_reviews (id, studio_id, project_id, step_key, decision, comment, author_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(Uuid::new_v4())
    .bind(c.studio_id)
    .bind(project)
    .bind(&key)
    .bind(decision)
    .bind(comment)
    .bind(&client_name)
    .execute(&mut *tx)
    .await?;
    // La réponse apparaît aussi dans la discussion, pour que le studio la voie.
    insert_message(&mut tx, c.studio_id, c.subject_id, "client", &client_name, &chat).await?;
    tx.commit().await?;
    load_room(&s, c.studio_id, c.subject_id).await.map(Json)
}

async fn project_reviews(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, project)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<Review>>> {
    auth.check_studio(studio)?;
    let rows = sqlx::query_as(
        "SELECT step_key, decision, comment, author_name, created_at FROM step_reviews
         WHERE studio_id = $1 AND project_id = $2 ORDER BY created_at DESC",
    )
    .bind(studio)
    .bind(project)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

// ---------- Discussion ----------

#[derive(Serialize, sqlx::FromRow)]
struct Message {
    id: Uuid,
    author_kind: String,
    author_name: String,
    body: String,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct NewMessage {
    body: String,
}

pub(crate) async fn insert_message(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    studio: Uuid,
    client: Uuid,
    kind: &str,
    author: &str,
    body: &str,
) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO messages (id, studio_id, client_id, author_kind, author_name, body) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::new_v4())
    .bind(studio)
    .bind(client)
    .bind(kind)
    .bind(author)
    .bind(body)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Les 200 derniers messages, du plus ancien au plus récent.
async fn list_messages(s: &AppState, studio: Uuid, client: Uuid) -> ApiResult<Vec<Message>> {
    let rows = sqlx::query_as(
        "SELECT * FROM (
            SELECT id, author_kind, author_name, body, created_at FROM messages
            WHERE studio_id = $1 AND client_id = $2 ORDER BY created_at DESC LIMIT 200
         ) m ORDER BY created_at",
    )
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?;
    Ok(rows)
}

async fn post_message(s: &AppState, session: &Session, client: Uuid, body: &str) -> ApiResult<Vec<Message>> {
    let body = body.trim();
    if body.is_empty() || body.chars().count() > 4000 {
        return Err(ApiError::BadRequest("message vide ou trop long".into()));
    }
    let (kind, sql) = match session.kind {
        Kind::Member => ("member", "SELECT name FROM members WHERE id = $1"),
        Kind::Client => ("client", "SELECT name FROM clients WHERE id = $1"),
    };
    let (author,): (String,) = sqlx::query_as(sql).bind(session.subject_id).fetch_one(&s.db).await?;
    let mut tx = s.db.begin().await?;
    insert_message(&mut tx, session.studio_id, client, kind, &author, body).await?;
    tx.commit().await?;
    list_messages(s, session.studio_id, client).await
}

async fn my_messages(State(s): State<AppState>, ClientSession(c): ClientSession) -> ApiResult<Json<Vec<Message>>> {
    list_messages(&s, c.studio_id, c.subject_id).await.map(Json)
}

async fn post_my_message(
    State(s): State<AppState>,
    ClientSession(c): ClientSession,
    Json(m): Json<NewMessage>,
) -> ApiResult<Json<Vec<Message>>> {
    post_message(&s, &c, c.subject_id, &m.body).await.map(Json)
}

async fn client_of_studio(s: &AppState, studio: Uuid, client: Uuid) -> ApiResult<()> {
    sqlx::query_as::<_, (Uuid,)>("SELECT id FROM clients WHERE id = $1 AND studio_id = $2")
        .bind(client)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .map(|_| ())
        .ok_or(ApiError::NotFound)
}

async fn studio_messages(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, client)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<Message>>> {
    auth.check_studio(studio)?;
    client_of_studio(&s, studio, client).await?;
    list_messages(&s, studio, client).await.map(Json)
}

async fn post_studio_message(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, client)): Path<(Uuid, Uuid)>,
    Json(m): Json<NewMessage>,
) -> ApiResult<Json<Vec<Message>>> {
    auth.check_studio(studio)?;
    client_of_studio(&s, studio, client).await?;
    post_message(&s, &auth.0, client, &m.body).await.map(Json)
}
