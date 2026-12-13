//! Boards (moodboards). Le studio en génère un depuis le profil de marque du
//! quiz : plusieurs directions (palette, typographies, images libres), puis
//! il les ajuste et les partage. Le client vote image par image et choisit
//! une direction, ce qui termine l'étape « Moodboards » du projet.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{delete, get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use studio_core::{
    forms::Profile,
    moodboard::{self, Direction},
    process::StepKind,
};
use uuid::Uuid;

use crate::{
    AppState,
    error::{ApiError, ApiResult},
    room::ClientSession,
    auth::MemberSession,
};

/// Images cherchées par piste de recherche à la génération.
const PER_QUERY: usize = 4;
/// Pistes interrogées par direction (les premières sont les plus parlantes).
const MAX_QUERIES: usize = 3;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/moodboard-directions", get(list_catalogue))
        .route("/api/studios/{studio}/boards", get(list_boards).post(create_board))
        .route("/api/studios/{studio}/boards/generate", post(generate_board))
        .route("/api/studios/{studio}/boards/{id}", get(get_board).put(rename_board).delete(delete_board))
        .route("/api/studios/{studio}/boards/{id}/share", post(share_board))
        .route("/api/studios/{studio}/boards/{id}/items", post(add_item))
        .route("/api/studios/{studio}/boards/{id}/items/{item}", delete(delete_item))
        .route("/api/studios/{studio}/boards/{id}/directions", post(add_direction))
        .route("/api/studios/{studio}/boards/{id}/directions/{key}", delete(delete_direction))
        .route("/api/studios/{studio}/boards/{id}/directions/{key}/more", post(more_images))
        .route("/api/room/boards/{id}", get(room_board))
        .route("/api/room/boards/{id}/items/{item}/vote", post(vote_item))
        .route("/api/room/boards/{id}/choose", post(choose_direction))
}

async fn list_catalogue() -> Json<Vec<Direction>> {
    Json(moodboard::catalogue())
}

// ---------- Lecture ----------

#[derive(Serialize, sqlx::FromRow)]
pub struct BoardSummary {
    pub id: Uuid,
    pub client_id: Option<Uuid>,
    pub project_id: Option<Uuid>,
    pub title: String,
    pub status: String,
    pub chosen_direction: Option<String>,
    pub updated_at: DateTime<Utc>,
    pub images: i64,
    pub covers: Vec<String>,
}

const SUMMARY_SQL: &str = "SELECT b.id, b.client_id, b.project_id, b.title, b.status, b.chosen_direction, b.updated_at,
        (SELECT count(*) FROM board_items i WHERE i.board_id = b.id) AS images,
        COALESCE(ARRAY(SELECT COALESCE(i.thumb, i.url) FROM board_items i WHERE i.board_id = b.id ORDER BY i.position LIMIT 4), '{}') AS covers
 FROM boards b";

#[derive(Serialize, sqlx::FromRow)]
struct DirectionRow {
    key: String,
    name: String,
    summary: String,
    palette: serde_json::Value,
    fonts: Option<serde_json::Value>,
    fit: Option<i32>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Item {
    id: Uuid,
    direction: Option<String>,
    url: String,
    thumb: Option<String>,
    width: Option<i32>,
    height: Option<i32>,
    caption: String,
    credit: Option<String>,
    source_url: Option<String>,
    client_vote: Option<String>,
    client_comment: Option<String>,
}

#[derive(Serialize)]
struct Board {
    id: Uuid,
    client_id: Option<Uuid>,
    project_id: Option<Uuid>,
    title: String,
    status: String,
    chosen_direction: Option<String>,
    chosen_comment: Option<String>,
    chosen_at: Option<DateTime<Utc>>,
    directions: Vec<DirectionRow>,
    items: Vec<Item>,
}

async fn load_board(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<Board> {
    #[allow(clippy::type_complexity)]
    let row: (Option<Uuid>, Option<Uuid>, String, String, Option<String>, Option<String>, Option<DateTime<Utc>>) =
        sqlx::query_as(
            "SELECT client_id, project_id, title, status, chosen_direction, chosen_comment, chosen_at
             FROM boards WHERE id = $1 AND studio_id = $2",
        )
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let directions = sqlx::query_as(
        "SELECT key, name, summary, palette, fonts, fit FROM board_directions WHERE board_id = $1 ORDER BY position",
    )
    .bind(id)
    .fetch_all(&s.db)
    .await?;
    let items = sqlx::query_as(
        "SELECT id, direction, url, thumb, width, height, caption, credit, source_url, client_vote, client_comment
         FROM board_items WHERE board_id = $1 ORDER BY position",
    )
    .bind(id)
    .fetch_all(&s.db)
    .await?;
    let (client_id, project_id, title, status, chosen_direction, chosen_comment, chosen_at) = row;
    Ok(Board { id, client_id, project_id, title, status, chosen_direction, chosen_comment, chosen_at, directions, items })
}

#[derive(Deserialize)]
struct ListQuery {
    client: Option<Uuid>,
}

async fn list_boards(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<Vec<BoardSummary>>> {
    auth.check_studio(studio)?;
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SUMMARY_SQL} WHERE b.studio_id = $1 AND ($2::uuid IS NULL OR b.client_id = $2) ORDER BY b.updated_at DESC"
    )))
    .bind(studio)
    .bind(q.client)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

/// Boards partagés avec un client (pour son espace).
pub async fn shared_with(s: &AppState, studio: Uuid, client: Uuid) -> ApiResult<Vec<BoardSummary>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SUMMARY_SQL} WHERE b.studio_id = $1 AND b.client_id = $2 AND b.status = 'shared' ORDER BY b.updated_at DESC"
    )))
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?)
}

async fn get_board(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Board>> {
    auth.check_studio(studio)?;
    load_board(&s, studio, id).await.map(Json)
}

// ---------- Création ----------

#[derive(Deserialize)]
struct NewBoard {
    title: Option<String>,
    client_id: Option<Uuid>,
    project_id: Option<Uuid>,
}

/// Vérifie que le client (et le projet) appartiennent au studio.
async fn check_owner(s: &AppState, studio: Uuid, client: Option<Uuid>, project: Option<Uuid>) -> ApiResult<()> {
    if let Some(c) = client {
        sqlx::query_as::<_, (Uuid,)>("SELECT id FROM clients WHERE id = $1 AND studio_id = $2")
            .bind(c)
            .bind(studio)
            .fetch_optional(&s.db)
            .await?
            .ok_or(ApiError::NotFound)?;
    }
    if let Some(p) = project {
        let (owner,): (Uuid,) = sqlx::query_as("SELECT client_id FROM projects WHERE id = $1 AND studio_id = $2")
            .bind(p)
            .bind(studio)
            .fetch_optional(&s.db)
            .await?
            .ok_or(ApiError::NotFound)?;
        if client.is_some_and(|c| c != owner) {
            return Err(ApiError::BadRequest("ce projet n'appartient pas à ce client".into()));
        }
    }
    Ok(())
}

async fn insert_board(s: &AppState, studio: Uuid, title: &str, client: Option<Uuid>, project: Option<Uuid>) -> ApiResult<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO boards (id, studio_id, client_id, project_id, title) VALUES ($1, $2, $3, $4, $5)")
        .bind(id)
        .bind(studio)
        .bind(client)
        .bind(project)
        .bind(title)
        .execute(&s.db)
        .await?;
    Ok(id)
}

async fn create_board(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(v): Json<NewBoard>,
) -> ApiResult<Json<Board>> {
    auth.check_studio(studio)?;
    check_owner(&s, studio, v.client_id, v.project_id).await?;
    let title = v.title.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or("Nouveau board");
    let id = insert_board(&s, studio, title, v.client_id, v.project_id).await?;
    load_board(&s, studio, id).await.map(Json)
}

/// Ajoute une direction au board et cherche ses images en parallèle.
async fn add_direction_with_images(s: &AppState, board: Uuid, d: &Direction) -> ApiResult<()> {
    let (position,): (i32,) =
        sqlx::query_as("SELECT COALESCE(max(position) + 1, 0) FROM board_directions WHERE board_id = $1")
            .bind(board)
            .fetch_one(&s.db)
            .await?;
    sqlx::query(
        "INSERT INTO board_directions (board_id, key, name, summary, palette, fonts, queries, fit, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(board)
    .bind(&d.key)
    .bind(&d.name)
    .bind(&d.summary)
    .bind(serde_json::to_value(&d.palette)?)
    .bind(serde_json::to_value(&d.fonts)?)
    .bind(serde_json::to_value(&d.queries)?)
    .bind((d.fit > 0).then_some(d.fit as i32))
    .bind(position)
    .execute(&s.db)
    .await?;
    fetch_images(s, board, &d.key, &d.queries, 1).await
}

async fn fetch_images(s: &AppState, board: Uuid, key: &str, queries: &[String], page: u32) -> ApiResult<()> {
    // Requêtes l'une après l'autre : la banque d'images limite les rafales.
    let mut found = Vec::new();
    for (i, q) in queries.iter().take(MAX_QUERIES).enumerate() {
        found.push((i, crate::images::search(&s.http, q, PER_QUERY, page).await));
    }
    // On alterne les pistes pour que le board ne soit pas rangé par requête.
    let mut ordered = Vec::new();
    for round in 0..PER_QUERY {
        for (_, imgs) in &found {
            if let Some(img) = imgs.get(round) {
                ordered.push(img.clone());
            }
        }
    }
    let existing: Vec<(String,)> = sqlx::query_as("SELECT url FROM board_items WHERE board_id = $1")
        .bind(board)
        .fetch_all(&s.db)
        .await?;
    let (mut position,): (i32,) =
        sqlx::query_as("SELECT COALESCE(max(position) + 1, 0) FROM board_items WHERE board_id = $1")
            .bind(board)
            .fetch_one(&s.db)
            .await?;
    for img in ordered {
        if existing.iter().any(|(u,)| *u == img.url) {
            continue;
        }
        sqlx::query(
            "INSERT INTO board_items (id, board_id, direction, url, thumb, width, height, caption, credit, source_url, position)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(Uuid::new_v4())
        .bind(board)
        .bind(key)
        .bind(&img.url)
        .bind(&img.thumb)
        .bind(img.width)
        .bind(img.height)
        .bind(&img.title)
        .bind(&img.credit)
        .bind(&img.source_url)
        .bind(position)
        .execute(&s.db)
        .await?;
        position += 1;
    }
    sqlx::query("UPDATE boards SET updated_at = now() WHERE id = $1").bind(board).execute(&s.db).await?;
    Ok(())
}

#[derive(Deserialize)]
struct Generate {
    client_id: Uuid,
    project_id: Option<Uuid>,
    /// Nombre de directions (2 à 4, 3 par défaut).
    directions: Option<usize>,
}

/// Génère un moodboard à partir du profil de marque du dernier quiz rempli.
async fn generate_board(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(v): Json<Generate>,
) -> ApiResult<Json<Board>> {
    auth.check_studio(studio)?;
    check_owner(&s, studio, Some(v.client_id), v.project_id).await?;
    let found: Option<(serde_json::Value, Uuid)> = sqlx::query_as(
        "SELECT f.profile, f.project_id FROM form_requests f JOIN projects p ON p.id = f.project_id
         WHERE f.studio_id = $1 AND p.client_id = $2 AND ($3::uuid IS NULL OR f.project_id = $3)
           AND f.profile IS NOT NULL AND f.form_id = 'quiz-decouverte'
         ORDER BY f.submitted_at DESC LIMIT 1",
    )
    .bind(studio)
    .bind(v.client_id)
    .bind(v.project_id)
    .fetch_optional(&s.db)
    .await?;
    let (profile, project) = found.ok_or_else(|| {
        ApiError::BadRequest("le client n'a pas encore rempli le quiz de découverte : le board se génère à partir de ses réponses".into())
    })?;
    let profile: Profile = serde_json::from_value(profile)?;
    let directions = moodboard::directions(&profile, v.directions.unwrap_or(3).clamp(2, 4));
    let id = insert_board(&s, studio, "Moodboard", Some(v.client_id), Some(project)).await?;
    for d in &directions {
        add_direction_with_images(&s, id, d).await?;
    }
    load_board(&s, studio, id).await.map(Json)
}

// ---------- Édition (studio) ----------

async fn owned(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<()> {
    sqlx::query_as::<_, (Uuid,)>("SELECT id FROM boards WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .map(|_| ())
        .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
struct Rename {
    title: String,
}

async fn rename_board(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<Rename>,
) -> ApiResult<Json<Board>> {
    auth.check_studio(studio)?;
    let title = v.title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err(ApiError::BadRequest("titre vide ou trop long".into()));
    }
    let r = sqlx::query("UPDATE boards SET title = $3, updated_at = now() WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .bind(title)
        .execute(&s.db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    load_board(&s, studio, id).await.map(Json)
}

async fn delete_board(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<serde_json::Value>> {
    auth.check_studio(studio)?;
    let r = sqlx::query("DELETE FROM boards WHERE id = $1 AND studio_id = $2").bind(id).bind(studio).execute(&s.db).await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn share_board(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Board>> {
    auth.check_studio(studio)?;
    let b = load_board(&s, studio, id).await?;
    if b.client_id.is_none() {
        return Err(ApiError::BadRequest("rattachez d'abord ce board à un client".into()));
    }
    if b.items.is_empty() && b.directions.is_empty() {
        return Err(ApiError::BadRequest("ajoutez au moins une direction ou une image avant de partager".into()));
    }
    sqlx::query("UPDATE boards SET status = 'shared', updated_at = now() WHERE id = $1").bind(id).execute(&s.db).await?;
    load_board(&s, studio, id).await.map(Json)
}

#[derive(Deserialize)]
struct NewItem {
    url: String,
    direction: Option<String>,
    #[serde(default)]
    caption: String,
}

async fn add_item(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<NewItem>,
) -> ApiResult<Json<Board>> {
    auth.check_studio(studio)?;
    owned(&s, studio, id).await?;
    let url = v.url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.len() > 2000 {
        return Err(ApiError::BadRequest("collez l'adresse complète d'une image (https://…)".into()));
    }
    if let Some(d) = &v.direction {
        sqlx::query_as::<_, (String,)>("SELECT key FROM board_directions WHERE board_id = $1 AND key = $2")
            .bind(id)
            .bind(d)
            .fetch_optional(&s.db)
            .await?
            .ok_or_else(|| ApiError::BadRequest("direction inconnue".into()))?;
    }
    sqlx::query(
        "INSERT INTO board_items (id, board_id, direction, url, caption, position)
         VALUES ($1, $2, $3, $4, $5, (SELECT COALESCE(max(position) + 1, 0) FROM board_items WHERE board_id = $2))",
    )
    .bind(Uuid::new_v4())
    .bind(id)
    .bind(&v.direction)
    .bind(url)
    .bind(v.caption.trim())
    .execute(&s.db)
    .await?;
    sqlx::query("UPDATE boards SET updated_at = now() WHERE id = $1").bind(id).execute(&s.db).await?;
    load_board(&s, studio, id).await.map(Json)
}

async fn delete_item(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id, item)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<Json<Board>> {
    auth.check_studio(studio)?;
    owned(&s, studio, id).await?;
    sqlx::query("DELETE FROM board_items WHERE id = $1 AND board_id = $2").bind(item).bind(id).execute(&s.db).await?;
    load_board(&s, studio, id).await.map(Json)
}

#[derive(Deserialize)]
struct NewDirection {
    key: String,
}

async fn add_direction(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<NewDirection>,
) -> ApiResult<Json<Board>> {
    auth.check_studio(studio)?;
    owned(&s, studio, id).await?;
    let d = moodboard::archetype(&v.key).ok_or_else(|| ApiError::BadRequest("direction inconnue".into()))?;
    let exists: Option<(String,)> = sqlx::query_as("SELECT key FROM board_directions WHERE board_id = $1 AND key = $2")
        .bind(id)
        .bind(&d.key)
        .fetch_optional(&s.db)
        .await?;
    if exists.is_some() {
        return Err(ApiError::Conflict("cette direction est déjà sur le board".into()));
    }
    add_direction_with_images(&s, id, &d).await?;
    load_board(&s, studio, id).await.map(Json)
}

async fn delete_direction(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id, key)): Path<(Uuid, Uuid, String)>,
) -> ApiResult<Json<Board>> {
    auth.check_studio(studio)?;
    owned(&s, studio, id).await?;
    let mut tx = s.db.begin().await?;
    sqlx::query("DELETE FROM board_items WHERE board_id = $1 AND direction = $2").bind(id).bind(&key).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM board_directions WHERE board_id = $1 AND key = $2").bind(id).bind(&key).execute(&mut *tx).await?;
    tx.commit().await?;
    load_board(&s, studio, id).await.map(Json)
}

/// Cherche d'autres images pour une direction (page suivante des mêmes pistes).
async fn more_images(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id, key)): Path<(Uuid, Uuid, String)>,
) -> ApiResult<Json<Board>> {
    auth.check_studio(studio)?;
    owned(&s, studio, id).await?;
    let (queries,): (serde_json::Value,) =
        sqlx::query_as("SELECT queries FROM board_directions WHERE board_id = $1 AND key = $2")
            .bind(id)
            .bind(&key)
            .fetch_optional(&s.db)
            .await?
            .ok_or(ApiError::NotFound)?;
    let queries: Vec<String> = serde_json::from_value(queries)?;
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM board_items WHERE board_id = $1 AND direction = $2")
        .bind(id)
        .bind(&key)
        .fetch_one(&s.db)
        .await?;
    let per_page = (PER_QUERY * queries.len().clamp(1, MAX_QUERIES)) as i64;
    let page = (count / per_page + 1) as u32;
    fetch_images(&s, id, &key, &queries, page).await?;
    load_board(&s, studio, id).await.map(Json)
}

// ---------- Côté client ----------

async fn client_board(s: &AppState, c: &crate::auth::Session, id: Uuid) -> ApiResult<Board> {
    let b = load_board(s, c.studio_id, id).await?;
    if b.client_id != Some(c.subject_id) || b.status != "shared" {
        return Err(ApiError::NotFound);
    }
    Ok(b)
}

async fn room_board(State(s): State<AppState>, ClientSession(c): ClientSession, Path(id): Path<Uuid>) -> ApiResult<Json<Board>> {
    client_board(&s, &c, id).await.map(Json)
}

#[derive(Deserialize)]
struct Vote {
    /// `like`, `dislike`, ou absent pour retirer son vote.
    vote: Option<String>,
    comment: Option<String>,
}

async fn vote_item(
    State(s): State<AppState>,
    ClientSession(c): ClientSession,
    Path((id, item)): Path<(Uuid, Uuid)>,
    Json(v): Json<Vote>,
) -> ApiResult<Json<Board>> {
    let b = client_board(&s, &c, id).await?;
    if b.chosen_direction.is_some() {
        return Err(ApiError::Conflict("une direction a déjà été choisie".into()));
    }
    if !matches!(v.vote.as_deref(), None | Some("like") | Some("dislike")) {
        return Err(ApiError::BadRequest("vote invalide".into()));
    }
    let comment = v.comment.as_deref().map(str::trim).filter(|c| !c.is_empty());
    if comment.is_some_and(|c| c.chars().count() > 1000) {
        return Err(ApiError::BadRequest("commentaire trop long".into()));
    }
    let r = sqlx::query("UPDATE board_items SET client_vote = $3, client_comment = $4 WHERE id = $1 AND board_id = $2")
        .bind(item)
        .bind(id)
        .bind(&v.vote)
        .bind(comment)
        .execute(&s.db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    client_board(&s, &c, id).await.map(Json)
}

#[derive(Deserialize)]
struct Choose {
    direction: String,
    #[serde(default)]
    comment: String,
}

async fn choose_direction(
    State(s): State<AppState>,
    ClientSession(c): ClientSession,
    Path(id): Path<Uuid>,
    Json(v): Json<Choose>,
) -> ApiResult<Json<Board>> {
    let b = client_board(&s, &c, id).await?;
    let Some(dir) = b.directions.iter().find(|d| d.key == v.direction) else {
        return Err(ApiError::BadRequest("direction inconnue".into()));
    };
    let comment = v.comment.trim();
    if comment.chars().count() > 2000 {
        return Err(ApiError::BadRequest("commentaire trop long".into()));
    }
    let mut tx = s.db.begin().await?;
    let r = sqlx::query(
        "UPDATE boards SET chosen_direction = $2, chosen_comment = $3, chosen_at = now(), updated_at = now()
         WHERE id = $1 AND chosen_direction IS NULL",
    )
    .bind(id)
    .bind(&dir.key)
    .bind((!comment.is_empty()).then_some(comment))
    .execute(&mut *tx)
    .await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::Conflict("une direction a déjà été choisie".into()));
    }
    // Le choix termine l'étape « Moodboards » du projet et débloque la suite.
    if let Some(project) = b.project_id {
        crate::steps::complete_first_of_kind(&mut tx, project, StepKind::Moodboard).await?;
    }
    let (client_name,): (String,) = sqlx::query_as("SELECT name FROM clients WHERE id = $1")
        .bind(c.subject_id)
        .fetch_one(&mut *tx)
        .await?;
    let mut msg = format!("★ Direction choisie sur « {} » : {}", b.title, dir.name);
    if !comment.is_empty() {
        msg.push_str(&format!("\n{comment}"));
    }
    sqlx::query(
        "INSERT INTO messages (id, studio_id, client_id, author_kind, author_name, body) VALUES ($1, $2, $3, 'client', $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(c.studio_id)
    .bind(c.subject_id)
    .bind(&client_name)
    .bind(&msg)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    client_board(&s, &c, id).await.map(Json)
}
