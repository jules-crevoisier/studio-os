//! Canvas : surface libre du studio (post-it, textes, cadres, images, liens,
//! artefacts, flèches), partageable avec un client qui la consulte et y
//! épingle des commentaires.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post, put},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use studio_core::canvas::{self, Doc, Item, ItemKind};
use uuid::Uuid;

use crate::{
    AppState,
    auth::MemberSession,
    error::{ApiError, ApiResult},
    room::ClientSession,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/studios/{studio}/canvases", get(list).post(create))
        .route("/api/studios/{studio}/canvases/{id}", get(get_one).put(update).delete(remove))
        .route("/api/studios/{studio}/canvases/{id}/doc", put(save_doc))
        .route("/api/studios/{studio}/canvases/{id}/import-board", post(import_board))
        .route("/api/studios/{studio}/canvases/{id}/comments", post(comment_member))
        .route("/api/studios/{studio}/canvases/{id}/comments/{cid}", put(resolve_comment).delete(delete_comment))
        .route("/api/room/canvases", get(room_list))
        .route("/api/room/canvases/{id}", get(room_get))
        .route("/api/room/canvases/{id}/comments", post(comment_client))
}

#[derive(Serialize, sqlx::FromRow)]
struct Summary {
    id: Uuid,
    client_id: Option<Uuid>,
    title: String,
    shared: bool,
    items: i64,
    updated_at: DateTime<Utc>,
}

const SUMMARY: &str = "id, client_id, title, shared, jsonb_array_length(doc->'items')::BIGINT AS items, updated_at";

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    client_id: Option<Uuid>,
    title: String,
    doc: sqlx::types::Json<Doc>,
    version: i32,
    shared: bool,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Comment {
    id: Uuid,
    x: f64,
    y: f64,
    author_kind: String,
    author_name: String,
    body: String,
    resolved: bool,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct Full {
    id: Uuid,
    client_id: Option<Uuid>,
    title: String,
    doc: Doc,
    version: i32,
    shared: bool,
    updated_at: DateTime<Utc>,
    comments: Vec<Comment>,
    /// Artefacts cités dans le canvas : titre et adresse d'affichage.
    artifacts: Value,
}

async fn load_row(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<Row> {
    sqlx::query_as("SELECT id, client_id, title, doc, version, shared, updated_at FROM canvases WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn full(s: &AppState, studio: Uuid, row: Row) -> ApiResult<Full> {
    let comments: Vec<Comment> = sqlx::query_as(
        "SELECT id, x, y, author_kind, author_name, body, resolved, created_at FROM canvas_comments WHERE canvas_id = $1 ORDER BY created_at",
    )
    .bind(row.id)
    .fetch_all(&s.db)
    .await?;
    let ids: Vec<Uuid> = row.doc.items.iter().filter_map(|i| i.artifact_id.as_deref()).filter_map(|a| a.parse().ok()).collect();
    // Artefacts du studio, ou du même client que le canvas.
    let arts: Vec<(Uuid, String, String, Option<String>, Option<String>, String)> = sqlx::query_as(
        "SELECT id, title, kind, url, entry, token FROM artifacts
         WHERE studio_id = $1 AND id = ANY($2) AND (client_id IS NULL OR client_id IS NOT DISTINCT FROM $3)",
    )
    .bind(studio)
    .bind(&ids)
    .bind(row.client_id)
    .fetch_all(&s.db)
    .await?;
    let mut map = serde_json::Map::new();
    for (id, title, kind, url, entry, token) in arts {
        let view = if kind == "link" {
            let u = url.unwrap_or_default();
            let figma = matches!(studio_core::library::check_link(&u), Ok(studio_core::library::LinkKind::Figma));
            studio_core::artifacts::embed_url(&u, figma)
        } else {
            format!("/api/a/{id}/{token}/{}", entry.unwrap_or_else(|| "index.html".into()))
        };
        map.insert(id.to_string(), json!({ "title": title, "kind": kind, "view_url": view }));
    }
    Ok(Full {
        id: row.id,
        client_id: row.client_id,
        title: row.title,
        doc: row.doc.0,
        version: row.version,
        shared: row.shared,
        updated_at: row.updated_at,
        comments,
        artifacts: Value::Object(map),
    })
}

async fn check_client(s: &AppState, studio: Uuid, client: Option<Uuid>) -> ApiResult<()> {
    if let Some(c) = client {
        let ok: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM clients WHERE id = $1 AND studio_id = $2")
            .bind(c)
            .bind(studio)
            .fetch_optional(&s.db)
            .await?;
        ok.ok_or_else(|| ApiError::BadRequest("client inconnu".into()))?;
    }
    Ok(())
}

fn clean_title(t: &str) -> ApiResult<String> {
    let t: String = t.trim().chars().take(120).collect();
    if t.is_empty() {
        return Err(ApiError::BadRequest("titre obligatoire".into()));
    }
    Ok(t)
}

// ---------------------------------------------------------------- studio

#[derive(Deserialize)]
struct Scope {
    client: Option<Uuid>,
    all: Option<bool>,
}

async fn list(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>, Query(q): Query<Scope>) -> ApiResult<Json<Vec<Summary>>> {
    auth.check_studio(studio)?;
    let rows = if q.all.unwrap_or(false) {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {SUMMARY} FROM canvases WHERE studio_id = $1 ORDER BY updated_at DESC")))
            .bind(studio)
            .fetch_all(&s.db)
            .await?
    } else {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {SUMMARY} FROM canvases WHERE studio_id = $1 AND client_id IS NOT DISTINCT FROM $2 ORDER BY updated_at DESC"
        )))
        .bind(studio)
        .bind(q.client)
        .fetch_all(&s.db)
        .await?
    };
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewCanvas {
    title: String,
    client_id: Option<Uuid>,
}

async fn create(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>, Json(v): Json<NewCanvas>) -> ApiResult<Json<Full>> {
    auth.check_studio(studio)?;
    check_client(&s, studio, v.client_id).await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO canvases (id, studio_id, client_id, title) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(studio)
        .bind(v.client_id)
        .bind(clean_title(&v.title)?)
        .execute(&s.db)
        .await?;
    let row = load_row(&s, studio, id).await?;
    full(&s, studio, row).await.map(Json)
}

async fn get_one(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Full>> {
    auth.check_studio(studio)?;
    let row = load_row(&s, studio, id).await?;
    full(&s, studio, row).await.map(Json)
}

#[derive(Deserialize)]
struct Patch {
    title: Option<String>,
    shared: Option<bool>,
    #[serde(default, deserialize_with = "some")]
    client_id: Option<Option<Uuid>>,
}

fn some<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<Uuid>>, D::Error> {
    Option::<Uuid>::deserialize(d).map(Some)
}

async fn update(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>, Json(p): Json<Patch>) -> ApiResult<Json<Full>> {
    auth.check_studio(studio)?;
    let row = load_row(&s, studio, id).await?;
    let title = match &p.title {
        Some(t) => clean_title(t)?,
        None => row.title.clone(),
    };
    let client = p.client_id.unwrap_or(row.client_id);
    check_client(&s, studio, client).await?;
    let moved = client != row.client_id;
    let shared = client.is_some() && !moved && p.shared.unwrap_or(row.shared);
    sqlx::query("UPDATE canvases SET title = $3, client_id = $4, shared = $5, updated_at = now() WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .bind(&title)
        .bind(client)
        .bind(shared)
        .execute(&s.db)
        .await?;
    let row = load_row(&s, studio, id).await?;
    full(&s, studio, row).await.map(Json)
}

async fn remove(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<StatusCode> {
    auth.check_studio(studio)?;
    let r = sqlx::query("DELETE FROM canvases WHERE id = $1 AND studio_id = $2").bind(id).bind(studio).execute(&s.db).await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct SaveDoc {
    doc: Doc,
    /// Version lue : si quelqu'un a enregistré entre-temps, 409.
    version: i32,
}

#[derive(Serialize)]
struct Saved {
    version: i32,
    updated_at: DateTime<Utc>,
}

async fn save_doc(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>, Json(v): Json<SaveDoc>) -> ApiResult<Json<Saved>> {
    auth.check_studio(studio)?;
    let mut doc = v.doc;
    doc.prune_arrows();
    doc.validate().map_err(ApiError::BadRequest)?;
    let row: Option<(i32, DateTime<Utc>)> = sqlx::query_as(
        "UPDATE canvases SET doc = $3, version = version + 1, updated_at = now()
         WHERE id = $1 AND studio_id = $2 AND version = $4 RETURNING version, updated_at",
    )
    .bind(id)
    .bind(studio)
    .bind(sqlx::types::Json(&doc))
    .bind(v.version)
    .fetch_optional(&s.db)
    .await?;
    match row {
        Some((version, updated_at)) => Ok(Json(Saved { version, updated_at })),
        None => {
            load_row(&s, studio, id).await?;
            Err(ApiError::Conflict("le canvas a été modifié ailleurs : rechargez-le".into()))
        }
    }
}

#[derive(Deserialize)]
struct ImportBoard {
    board_id: Uuid,
    version: i32,
}

/// Ajoute les images d'un board en grille sous le contenu existant.
async fn import_board(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>, Json(v): Json<ImportBoard>) -> ApiResult<Json<Full>> {
    auth.check_studio(studio)?;
    let row = load_row(&s, studio, id).await?;
    if row.version != v.version {
        return Err(ApiError::Conflict("le canvas a été modifié ailleurs : rechargez-le".into()));
    }
    let items: Vec<(String, Option<String>, Option<i32>, Option<i32>, String)> = sqlx::query_as(
        "SELECT i.url, i.thumb, i.width, i.height, i.caption FROM board_items i JOIN boards b ON b.id = i.board_id
         WHERE b.id = $1 AND b.studio_id = $2 ORDER BY i.direction NULLS FIRST, i.position LIMIT 60",
    )
    .bind(v.board_id)
    .bind(studio)
    .fetch_all(&s.db)
    .await?;
    if items.is_empty() {
        return Err(ApiError::BadRequest("ce board n'a pas d'images".into()));
    }
    let mut doc = row.doc.0;
    let sizes: Vec<(f64, f64)> = items.iter().map(|(_, _, w, h, _)| (w.unwrap_or(0) as f64, h.unwrap_or(0) as f64)).collect();
    let places = canvas::grid_below(&doc, &sizes, 5);
    for ((url, thumb, _, _, caption), (x, y, w, h)) in items.into_iter().zip(places) {
        let src = thumb.filter(|t| t.starts_with("http")).unwrap_or(url);
        doc.items.push(Item {
            id: format!("i{}", &Uuid::new_v4().simple().to_string()[..10]),
            kind: ItemKind::Image,
            x,
            y,
            w,
            h,
            text: (!caption.is_empty()).then_some(caption),
            color: None,
            src: Some(src),
            url: None,
            artifact_id: None,
            from: None,
            to: None,
        });
    }
    doc.validate().map_err(ApiError::BadRequest)?;
    sqlx::query("UPDATE canvases SET doc = $3, version = version + 1, updated_at = now() WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .bind(sqlx::types::Json(&doc))
        .execute(&s.db)
        .await?;
    let row = load_row(&s, studio, id).await?;
    full(&s, studio, row).await.map(Json)
}

#[derive(Deserialize)]
struct NewComment {
    x: f64,
    y: f64,
    body: String,
}

async fn insert_comment(s: &AppState, canvas: Uuid, kind: &str, author: &str, c: &NewComment) -> ApiResult<Comment> {
    let body: String = c.body.trim().chars().take(2000).collect();
    if body.is_empty() {
        return Err(ApiError::BadRequest("commentaire vide".into()));
    }
    if !c.x.is_finite() || !c.y.is_finite() || c.x.abs() > canvas::LIMIT || c.y.abs() > canvas::LIMIT {
        return Err(ApiError::BadRequest("position invalide".into()));
    }
    Ok(sqlx::query_as(
        "INSERT INTO canvas_comments (id, canvas_id, x, y, author_kind, author_name, body) VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id, x, y, author_kind, author_name, body, resolved, created_at",
    )
    .bind(Uuid::new_v4())
    .bind(canvas)
    .bind(c.x)
    .bind(c.y)
    .bind(kind)
    .bind(author)
    .bind(body)
    .fetch_one(&s.db)
    .await?)
}

async fn comment_member(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>, Json(c): Json<NewComment>) -> ApiResult<Json<Comment>> {
    auth.check_studio(studio)?;
    load_row(&s, studio, id).await?;
    let (name,): (String,) = sqlx::query_as("SELECT name FROM members WHERE id = $1").bind(auth.0.subject_id).fetch_one(&s.db).await?;
    insert_comment(&s, id, "member", &name, &c).await.map(Json)
}

#[derive(Deserialize)]
struct Resolve {
    resolved: bool,
}

async fn resolve_comment(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id, cid)): Path<(Uuid, Uuid, Uuid)>,
    Json(r): Json<Resolve>,
) -> ApiResult<StatusCode> {
    auth.check_studio(studio)?;
    load_row(&s, studio, id).await?;
    let n = sqlx::query("UPDATE canvas_comments SET resolved = $3 WHERE id = $1 AND canvas_id = $2")
        .bind(cid)
        .bind(id)
        .bind(r.resolved)
        .execute(&s.db)
        .await?;
    if n.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_comment(State(s): State<AppState>, auth: MemberSession, Path((studio, id, cid)): Path<(Uuid, Uuid, Uuid)>) -> ApiResult<StatusCode> {
    auth.check_studio(studio)?;
    load_row(&s, studio, id).await?;
    sqlx::query("DELETE FROM canvas_comments WHERE id = $1 AND canvas_id = $2").bind(cid).bind(id).execute(&s.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- client

async fn room_list(State(s): State<AppState>, ClientSession(c): ClientSession) -> ApiResult<Json<Vec<Summary>>> {
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {SUMMARY} FROM canvases WHERE studio_id = $1 AND client_id = $2 AND shared ORDER BY updated_at DESC"
    )))
    .bind(c.studio_id)
    .bind(c.subject_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

async fn room_row(s: &AppState, c: &crate::auth::Session, id: Uuid) -> ApiResult<Row> {
    sqlx::query_as(
        "SELECT id, client_id, title, doc, version, shared, updated_at FROM canvases
         WHERE id = $1 AND studio_id = $2 AND client_id = $3 AND shared",
    )
    .bind(id)
    .bind(c.studio_id)
    .bind(c.subject_id)
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError::NotFound)
}

async fn room_get(State(s): State<AppState>, ClientSession(c): ClientSession, Path(id): Path<Uuid>) -> ApiResult<Json<Full>> {
    let row = room_row(&s, &c, id).await?;
    full(&s, c.studio_id, row).await.map(Json)
}

async fn comment_client(State(s): State<AppState>, ClientSession(c): ClientSession, Path(id): Path<Uuid>, Json(v): Json<NewComment>) -> ApiResult<Json<Comment>> {
    let row = room_row(&s, &c, id).await?;
    let (name,): (String,) = sqlx::query_as("SELECT name FROM clients WHERE id = $1").bind(c.subject_id).fetch_one(&s.db).await?;
    let out = insert_comment(&s, id, "client", &name, &v).await?;
    let mut tx = s.db.begin().await?;
    crate::room::insert_message(&mut tx, c.studio_id, c.subject_id, "client", &name, &format!("💬 Commentaire sur le canvas « {} » : {}", row.title, out.body)).await?;
    tx.commit().await?;
    Ok(Json(out))
}
