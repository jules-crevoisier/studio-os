//! Documents versionnés : page rédigée, lien (Figma...) ou fichier (PDF...).
//! Le studio travaille sur un brouillon puis publie V1, V2... ; le client
//! voit la dernière version, la valide ou demande des modifications, et
//! commente.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use studio_core::library::{self, LinkKind};
use uuid::Uuid;

use crate::{
    AppState,
    auth::MemberSession,
    error::{ApiError, ApiResult},
    library::{FileOut, load_file},
    room::ClientSession,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/studios/{studio}/documents", get(list_documents).post(create_document))
        .route("/api/studios/{studio}/documents/{id}", get(get_document).put(save_draft).delete(delete_document))
        .route("/api/studios/{studio}/documents/{id}/publish", post(publish))
        .route("/api/studios/{studio}/documents/{id}/move", post(move_document))
        .route("/api/studios/{studio}/documents/{id}/comments", post(studio_comment))
        .route("/api/room/documents", get(room_documents))
        .route("/api/room/documents/{id}", get(room_document))
        .route("/api/room/documents/{id}/review", post(room_review))
        .route("/api/room/documents/{id}/comments", post(room_comment))
}

#[derive(Serialize, sqlx::FromRow)]
struct DocRow {
    id: Uuid,
    client_id: Option<Uuid>,
    project_id: Option<Uuid>,
    title: String,
    kind: String,
    draft_body: String,
    draft_url: Option<String>,
    draft_file: Option<Uuid>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Version {
    id: Uuid,
    number: i32,
    body: String,
    url: Option<String>,
    file_id: Option<Uuid>,
    note: String,
    needs_review: bool,
    decision: Option<String>,
    decided_at: Option<DateTime<Utc>>,
    decided_by: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Comment {
    id: Uuid,
    version: Option<i32>,
    author_kind: String,
    author_name: String,
    body: String,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct VersionOut {
    #[serde(flatten)]
    v: Version,
    file: Option<FileOut>,
    figma: bool,
}

#[derive(Serialize)]
struct DocOut {
    #[serde(flatten)]
    doc: DocRow,
    draft_file_info: Option<FileOut>,
    versions: Vec<VersionOut>,
    comments: Vec<Comment>,
}

#[derive(Serialize, sqlx::FromRow)]
struct DocSummary {
    id: Uuid,
    client_id: Option<Uuid>,
    project_id: Option<Uuid>,
    title: String,
    kind: String,
    updated_at: DateTime<Utc>,
    version: Option<i32>,
    needs_review: Option<bool>,
    decision: Option<String>,
    comments: i64,
}

const DOC_COLS: &str = "id, client_id, project_id, title, kind, draft_body, draft_url, draft_file, created_at, updated_at";
const VERSION_COLS: &str = "id, number, body, url, file_id, note, needs_review, decision, decided_at, decided_by, created_at";
const SUMMARY_SQL: &str = "SELECT d.id, d.client_id, d.project_id, d.title, d.kind, d.updated_at,
        v.number AS version, v.needs_review, v.decision,
        (SELECT COUNT(*) FROM document_comments c WHERE c.document_id = d.id) AS comments
    FROM documents d
    LEFT JOIN LATERAL (SELECT number, needs_review, decision FROM document_versions
                       WHERE document_id = d.id ORDER BY number DESC LIMIT 1) v ON true";

async fn load_doc(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<DocRow> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {DOC_COLS} FROM documents WHERE id = $1 AND studio_id = $2")))
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn file_info(s: &AppState, studio: Uuid, id: Option<Uuid>) -> ApiResult<Option<FileOut>> {
    match id {
        Some(id) => Ok(load_file(s, studio, id).await.ok().map(FileOut::from)),
        None => Ok(None),
    }
}

async fn doc_out(s: &AppState, studio: Uuid, doc: DocRow, client_view: bool) -> ApiResult<DocOut> {
    let versions: Vec<Version> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {VERSION_COLS} FROM document_versions WHERE document_id = $1 ORDER BY number DESC"
    )))
    .bind(doc.id)
    .fetch_all(&s.db)
    .await?;
    let mut out = vec![];
    for v in versions {
        let file = file_info(s, studio, v.file_id).await?;
        let figma = v.url.as_deref().is_some_and(|u| library::check_link(u) == Ok(LinkKind::Figma));
        out.push(VersionOut { v, file, figma });
    }
    let comments: Vec<Comment> = sqlx::query_as(
        "SELECT id, version, author_kind, author_name, body, created_at FROM document_comments
         WHERE document_id = $1 ORDER BY created_at",
    )
    .bind(doc.id)
    .fetch_all(&s.db)
    .await?;
    let draft_file_info = if client_view { None } else { file_info(s, studio, doc.draft_file).await? };
    let mut doc = doc;
    if client_view {
        // Le brouillon du studio reste privé.
        doc.draft_body.clear();
        doc.draft_url = None;
        doc.draft_file = None;
    }
    Ok(DocOut { doc, draft_file_info, versions: out, comments })
}

// ---------------------------------------------------------------- studio

#[derive(Deserialize)]
struct ScopeQuery {
    client: Option<Uuid>,
}

async fn list_documents(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Query(q): Query<ScopeQuery>,
) -> ApiResult<Json<Vec<DocSummary>>> {
    auth.check_studio(studio)?;
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SUMMARY_SQL} WHERE d.studio_id = $1 AND d.client_id IS NOT DISTINCT FROM $2 ORDER BY d.updated_at DESC"
    )))
    .bind(studio)
    .bind(q.client)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewDoc {
    client_id: Option<Uuid>,
    project_id: Option<Uuid>,
    title: String,
    kind: String,
}

fn title(raw: &str) -> ApiResult<String> {
    let t = raw.trim();
    if t.is_empty() || t.chars().count() > 160 {
        return Err(ApiError::BadRequest("titre requis (160 caractères au plus)".into()));
    }
    Ok(t.into())
}

async fn create_document(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(v): Json<NewDoc>,
) -> ApiResult<Json<DocOut>> {
    auth.check_studio(studio)?;
    if !matches!(v.kind.as_str(), "page" | "link" | "file") {
        return Err(ApiError::BadRequest("type : page, link ou file".into()));
    }
    let t = title(&v.title)?;
    if let Some(c) = v.client_id {
        let ok: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM clients WHERE id = $1 AND studio_id = $2").bind(c).bind(studio).fetch_optional(&s.db).await?;
        ok.ok_or_else(|| ApiError::BadRequest("client inconnu".into()))?;
    }
    if let Some(p) = v.project_id {
        let ok: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM projects WHERE id = $1 AND studio_id = $2 AND client_id IS NOT DISTINCT FROM $3")
            .bind(p).bind(studio).bind(v.client_id).fetch_optional(&s.db).await?;
        ok.ok_or_else(|| ApiError::BadRequest("projet inconnu pour ce client".into()))?;
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO documents (id, studio_id, client_id, project_id, title, kind) VALUES ($1, $2, $3, $4, $5, $6)")
        .bind(id)
        .bind(studio)
        .bind(v.client_id)
        .bind(v.project_id)
        .bind(t)
        .bind(&v.kind)
        .execute(&s.db)
        .await?;
    let doc = load_doc(&s, studio, id).await?;
    doc_out(&s, studio, doc, false).await.map(Json)
}

async fn get_document(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<DocOut>> {
    auth.check_studio(studio)?;
    let doc = load_doc(&s, studio, id).await?;
    doc_out(&s, studio, doc, false).await.map(Json)
}

#[derive(Deserialize)]
struct Draft {
    title: String,
    #[serde(default)]
    draft_body: String,
    draft_url: Option<String>,
    draft_file: Option<Uuid>,
}

async fn save_draft(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<Draft>,
) -> ApiResult<Json<DocOut>> {
    auth.check_studio(studio)?;
    let cur = load_doc(&s, studio, id).await?;
    let t = title(&v.title)?;
    if v.draft_body.len() > 200_000 {
        return Err(ApiError::BadRequest("texte trop long".into()));
    }
    let url = v.draft_url.as_deref().map(str::trim).filter(|u| !u.is_empty());
    if let Some(u) = url {
        library::check_link(u).map_err(|e| ApiError::BadRequest(e.into()))?;
    }
    if let Some(f) = v.draft_file {
        let file = load_file(&s, studio, f).await.map_err(|_| ApiError::BadRequest("fichier inconnu".into()))?;
        if file.client_id.is_some() && file.client_id != cur.client_id {
            return Err(ApiError::BadRequest("ce fichier appartient à un autre client".into()));
        }
    }
    sqlx::query(
        "UPDATE documents SET title = $3, draft_body = $4, draft_url = $5, draft_file = $6, updated_at = now()
         WHERE id = $1 AND studio_id = $2",
    )
    .bind(id)
    .bind(studio)
    .bind(t)
    .bind(&v.draft_body)
    .bind(url)
    .bind(v.draft_file)
    .execute(&s.db)
    .await?;
    let doc = load_doc(&s, studio, id).await?;
    doc_out(&s, studio, doc, false).await.map(Json)
}

#[derive(Deserialize)]
struct Publish {
    #[serde(default)]
    note: String,
    #[serde(default = "yes")]
    needs_review: bool,
}

fn yes() -> bool {
    true
}

/// Fige le brouillon en une nouvelle version. Pour un document client,
/// la version apparaît dans son espace et un message part dans la discussion.
async fn publish(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(p): Json<Publish>,
) -> ApiResult<Json<DocOut>> {
    auth.check_studio(studio)?;
    let doc = load_doc(&s, studio, id).await?;
    match doc.kind.as_str() {
        "page" if doc.draft_body.trim().is_empty() => return Err(ApiError::BadRequest("la page est vide".into())),
        "link" if doc.draft_url.is_none() => return Err(ApiError::BadRequest("ajoutez un lien avant de publier".into())),
        "file" if doc.draft_file.is_none() => return Err(ApiError::BadRequest("joignez un fichier avant de publier".into())),
        _ => {}
    }
    if p.note.chars().count() > 1000 {
        return Err(ApiError::BadRequest("note trop longue".into()));
    }
    let mut tx = s.db.begin().await?;
    // Verrou sur le document : deux publications simultanées ne prennent pas le même numéro.
    sqlx::query("SELECT id FROM documents WHERE id = $1 FOR UPDATE").bind(id).execute(&mut *tx).await?;
    let (n,): (i32,) = sqlx::query_as("SELECT COALESCE(MAX(number), 0) + 1 FROM document_versions WHERE document_id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO document_versions (id, document_id, number, body, url, file_id, note, needs_review)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(Uuid::new_v4())
    .bind(id)
    .bind(n)
    .bind(&doc.draft_body)
    .bind(&doc.draft_url)
    .bind(doc.draft_file)
    .bind(p.note.trim())
    .bind(p.needs_review && doc.client_id.is_some())
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE documents SET updated_at = now() WHERE id = $1").bind(id).execute(&mut *tx).await?;
    if let Some(client) = doc.client_id {
        let (author,): (String,) = sqlx::query_as("SELECT name FROM members WHERE id = $1").bind(auth.0.subject_id).fetch_one(&mut *tx).await?;
        let ask = if p.needs_review { " Elle attend votre avis." } else { "" };
        crate::room::insert_message(&mut tx, studio, client, "member", &author, &format!("📄 Nouvelle version V{n} de « {} ».{ask}", doc.title)).await?;
    }
    tx.commit().await?;
    let doc = load_doc(&s, studio, id).await?;
    doc_out(&s, studio, doc, false).await.map(Json)
}

#[derive(Deserialize)]
struct MoveTo {
    client_id: Option<Uuid>,
}

/// Déplace un document interne vers un client (ou le ramène au studio).
/// Les versions déjà publiées suivent le document.
async fn move_document(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<MoveTo>,
) -> ApiResult<Json<DocOut>> {
    auth.check_studio(studio)?;
    load_doc(&s, studio, id).await?;
    if let Some(c) = v.client_id {
        let ok: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM clients WHERE id = $1 AND studio_id = $2").bind(c).bind(studio).fetch_optional(&s.db).await?;
        ok.ok_or_else(|| ApiError::BadRequest("client inconnu".into()))?;
    }
    sqlx::query("UPDATE documents SET client_id = $3, project_id = NULL, updated_at = now() WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .bind(v.client_id)
        .execute(&s.db)
        .await?;
    let doc = load_doc(&s, studio, id).await?;
    doc_out(&s, studio, doc, false).await.map(Json)
}

async fn delete_document(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<serde_json::Value>> {
    auth.check_studio(studio)?;
    let done = sqlx::query("DELETE FROM documents WHERE id = $1 AND studio_id = $2").bind(id).bind(studio).execute(&s.db).await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct NewComment {
    body: String,
}

async fn add_comment(s: &AppState, doc: Uuid, kind: &str, author: &str, body: &str) -> ApiResult<()> {
    let body = body.trim();
    if body.is_empty() || body.chars().count() > 4000 {
        return Err(ApiError::BadRequest("commentaire vide ou trop long".into()));
    }
    sqlx::query(
        "INSERT INTO document_comments (id, document_id, version, author_kind, author_name, body)
         VALUES ($1, $2, (SELECT MAX(number) FROM document_versions WHERE document_id = $2), $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(doc)
    .bind(kind)
    .bind(author)
    .bind(body)
    .execute(&s.db)
    .await?;
    Ok(())
}

async fn studio_comment(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(c): Json<NewComment>,
) -> ApiResult<Json<DocOut>> {
    auth.check_studio(studio)?;
    load_doc(&s, studio, id).await?;
    let (author,): (String,) = sqlx::query_as("SELECT name FROM members WHERE id = $1").bind(auth.0.subject_id).fetch_one(&s.db).await?;
    add_comment(&s, id, "studio", &author, &c.body).await?;
    let doc = load_doc(&s, studio, id).await?;
    doc_out(&s, studio, doc, false).await.map(Json)
}

// ---------------------------------------------------------------- client

/// Document visible par le client : le sien, avec au moins une version publiée.
async fn client_doc(s: &AppState, studio: Uuid, client: Uuid, id: Uuid) -> ApiResult<DocRow> {
    let doc = load_doc(s, studio, id).await?;
    let (published,): (bool,) = sqlx::query_as("SELECT EXISTS (SELECT 1 FROM document_versions WHERE document_id = $1)")
        .bind(id)
        .fetch_one(&s.db)
        .await?;
    if doc.client_id != Some(client) || !published {
        return Err(ApiError::NotFound);
    }
    Ok(doc)
}

async fn room_documents(State(s): State<AppState>, ClientSession(c): ClientSession) -> ApiResult<Json<Vec<DocSummary>>> {
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SUMMARY_SQL} WHERE d.studio_id = $1 AND d.client_id = $2 AND v.number IS NOT NULL ORDER BY d.updated_at DESC"
    )))
    .bind(c.studio_id)
    .bind(c.subject_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

async fn room_document(
    State(s): State<AppState>,
    ClientSession(c): ClientSession,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<DocOut>> {
    let doc = client_doc(&s, c.studio_id, c.subject_id, id).await?;
    doc_out(&s, c.studio_id, doc, true).await.map(Json)
}

#[derive(Deserialize)]
struct Review {
    decision: String,
    #[serde(default)]
    comment: String,
}

/// Avis du client sur la dernière version : validée, ou modifications demandées
/// (commentaire obligatoire). Une seule décision par version.
async fn room_review(
    State(s): State<AppState>,
    ClientSession(c): ClientSession,
    Path(id): Path<Uuid>,
    Json(r): Json<Review>,
) -> ApiResult<Json<DocOut>> {
    let doc = client_doc(&s, c.studio_id, c.subject_id, id).await?;
    if !matches!(r.decision.as_str(), "approved" | "changes") {
        return Err(ApiError::BadRequest("décision : approved ou changes".into()));
    }
    if r.decision == "changes" && r.comment.trim().is_empty() {
        return Err(ApiError::BadRequest("dites ce que vous aimeriez changer".into()));
    }
    let (name,): (String,) = sqlx::query_as("SELECT name FROM clients WHERE id = $1").bind(c.subject_id).fetch_one(&s.db).await?;
    let mut tx = s.db.begin().await?;
    let done: Option<(i32,)> = sqlx::query_as(
        "UPDATE document_versions SET decision = $2, decided_at = now(), decided_by = $3
         WHERE id = (SELECT id FROM document_versions WHERE document_id = $1 ORDER BY number DESC LIMIT 1)
           AND decision IS NULL AND needs_review
         RETURNING number",
    )
    .bind(id)
    .bind(&r.decision)
    .bind(&name)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((n,)) = done else {
        return Err(ApiError::Conflict("cette version a déjà reçu un avis, ou n'en attend pas".into()));
    };
    let verb = if r.decision == "approved" { "✓ Validé" } else { "↺ Modifications demandées sur" };
    let comment = r.comment.trim();
    let msg = if comment.is_empty() { format!("{verb} « {} » (V{n})", doc.title) } else { format!("{verb} « {} » (V{n})\n{comment}", doc.title) };
    crate::room::insert_message(&mut tx, c.studio_id, c.subject_id, "client", &name, &msg).await?;
    tx.commit().await?;
    if !comment.is_empty() {
        add_comment(&s, id, "client", &name, comment).await?;
    }
    let doc = load_doc(&s, c.studio_id, id).await?;
    doc_out(&s, c.studio_id, doc, true).await.map(Json)
}

async fn room_comment(
    State(s): State<AppState>,
    ClientSession(c): ClientSession,
    Path(id): Path<Uuid>,
    Json(b): Json<NewComment>,
) -> ApiResult<Json<DocOut>> {
    client_doc(&s, c.studio_id, c.subject_id, id).await?;
    let (name,): (String,) = sqlx::query_as("SELECT name FROM clients WHERE id = $1").bind(c.subject_id).fetch_one(&s.db).await?;
    add_comment(&s, id, "client", &name, &b.body).await?;
    let doc = load_doc(&s, c.studio_id, id).await?;
    doc_out(&s, c.studio_id, doc, true).await.map(Json)
}
