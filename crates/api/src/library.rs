//! Bibliothèque : dossiers et fichiers du studio et de chaque client, avec
//! partage explicite vers l'espace client. Les fichiers sont stockés sur
//! disque (`FILES_DIR`) ; un stockage objet (R2, S3) se branchera ici.

use std::path::PathBuf;

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use studio_core::library;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{Kind, MemberSession, Session},
    error::{ApiError, ApiResult},
    room::ClientSession,
};

pub fn router() -> Router<AppState> {
    let upload_limit = DefaultBodyLimit::max(library::MAX_FILE_BYTES + 1024);
    Router::new()
        .route("/api/studios/{studio}/library", get(list_library))
        .route("/api/studios/{studio}/library/folders", post(create_folder))
        .route("/api/studios/{studio}/library/folders/{id}", put(rename_folder).delete(delete_folder))
        .route("/api/studios/{studio}/library/files", post(upload_studio).layer(upload_limit.clone()))
        .route("/api/studios/{studio}/library/files/{id}", put(update_file).delete(delete_file))
        .route("/api/studios/{studio}/library/files/{id}/duplicate", post(duplicate_file))
        .route("/api/files/{id}/raw", get(raw_file))
        .route("/api/room/library", get(room_library))
        .route("/api/room/library/files", post(upload_client).layer(upload_limit))
}

// ---------------------------------------------------------------- stockage

fn blob_path(s: &AppState, studio: Uuid, id: Uuid) -> PathBuf {
    s.files_dir.join(studio.to_string()).join(id.to_string())
}

async fn write_blob(s: &AppState, studio: Uuid, id: Uuid, bytes: &[u8]) -> ApiResult<()> {
    let path = blob_path(s, studio, id);
    if let Some(dir) = path.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    // Écriture atomique : fichier temporaire puis renommage.
    let tmp = path.with_extension("part");
    tokio::fs::write(&tmp, bytes).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    tokio::fs::rename(&tmp, &path).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(())
}

pub(crate) async fn remove_blob(s: &AppState, studio: Uuid, id: Uuid) {
    let _ = tokio::fs::remove_file(blob_path(s, studio, id)).await;
}

// ---------------------------------------------------------------- modèle

#[derive(Serialize, sqlx::FromRow, Clone)]
pub struct FileRow {
    pub id: Uuid,
    pub client_id: Option<Uuid>,
    pub folder_id: Option<Uuid>,
    pub name: String,
    pub mime: String,
    pub size: i64,
    pub shared: bool,
    pub uploaded_by: String,
    pub uploader_name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct FileOut {
    #[serde(flatten)]
    pub row: FileRow,
    pub family: &'static str,
    pub url: String,
}

impl From<FileRow> for FileOut {
    fn from(row: FileRow) -> Self {
        let family = library::family(&row.mime);
        let url = format!("/api/files/{}/raw", row.id);
        FileOut { row, family, url }
    }
}

#[derive(Serialize, sqlx::FromRow)]
struct Folder {
    id: Uuid,
    client_id: Option<Uuid>,
    parent_id: Option<Uuid>,
    name: String,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct LibraryOut {
    folders: Vec<Folder>,
    files: Vec<FileOut>,
}

pub const FILE_COLS: &str = "id, client_id, folder_id, name, mime, size, shared, uploaded_by, uploader_name, created_at";

pub async fn load_file(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<FileRow> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {FILE_COLS} FROM files WHERE id = $1 AND studio_id = $2")))
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)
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

/// Un dossier doit appartenir au même espace (studio ou client) que l'élément.
async fn check_folder(s: &AppState, studio: Uuid, client: Option<Uuid>, folder: Option<Uuid>) -> ApiResult<()> {
    if let Some(f) = folder {
        let ok: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM folders WHERE id = $1 AND studio_id = $2 AND client_id IS NOT DISTINCT FROM $3",
        )
        .bind(f)
        .bind(studio)
        .bind(client)
        .fetch_optional(&s.db)
        .await?;
        ok.ok_or_else(|| ApiError::BadRequest("dossier inconnu dans cet espace".into()))?;
    }
    Ok(())
}

// ---------------------------------------------------------------- côté studio

#[derive(Deserialize)]
struct ScopeQuery {
    /// Absent : espace interne du studio.
    client: Option<Uuid>,
}

async fn list_scope(s: &AppState, studio: Uuid, client: Option<Uuid>, shared_only: bool) -> ApiResult<LibraryOut> {
    let folders: Vec<Folder> = sqlx::query_as(
        "SELECT id, client_id, parent_id, name, created_at FROM folders
         WHERE studio_id = $1 AND client_id IS NOT DISTINCT FROM $2 ORDER BY lower(name)",
    )
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?;
    let files: Vec<FileRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {FILE_COLS} FROM files WHERE studio_id = $1 AND client_id IS NOT DISTINCT FROM $2 {}
         ORDER BY created_at DESC",
        if shared_only { "AND shared" } else { "" }
    )))
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?;
    Ok(LibraryOut { folders, files: files.into_iter().map(FileOut::from).collect() })
}

async fn list_library(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Query(q): Query<ScopeQuery>,
) -> ApiResult<Json<LibraryOut>> {
    auth.check_studio(studio)?;
    check_client(&s, studio, q.client).await?;
    list_scope(&s, studio, q.client, false).await.map(Json)
}

#[derive(Deserialize)]
struct NewFolder {
    client_id: Option<Uuid>,
    parent_id: Option<Uuid>,
    name: String,
}

fn folder_name(raw: &str) -> ApiResult<String> {
    let n = raw.trim();
    if n.is_empty() || n.chars().count() > 80 || n.contains(['/', '\\']) {
        return Err(ApiError::BadRequest("nom de dossier invalide".into()));
    }
    Ok(n.into())
}

async fn create_folder(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(v): Json<NewFolder>,
) -> ApiResult<Json<Folder>> {
    auth.check_studio(studio)?;
    check_client(&s, studio, v.client_id).await?;
    check_folder(&s, studio, v.client_id, v.parent_id).await?;
    let name = folder_name(&v.name)?;
    let f: Folder = sqlx::query_as(
        "INSERT INTO folders (id, studio_id, client_id, parent_id, name) VALUES ($1, $2, $3, $4, $5)
         RETURNING id, client_id, parent_id, name, created_at",
    )
    .bind(Uuid::new_v4())
    .bind(studio)
    .bind(v.client_id)
    .bind(v.parent_id)
    .bind(name)
    .fetch_one(&s.db)
    .await?;
    Ok(Json(f))
}

#[derive(Deserialize)]
struct FolderName {
    name: String,
}

async fn rename_folder(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<FolderName>,
) -> ApiResult<Json<Folder>> {
    auth.check_studio(studio)?;
    let name = folder_name(&v.name)?;
    sqlx::query_as(
        "UPDATE folders SET name = $3 WHERE id = $1 AND studio_id = $2 RETURNING id, client_id, parent_id, name, created_at",
    )
    .bind(id)
    .bind(studio)
    .bind(name)
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError::NotFound)
    .map(Json)
}

/// Supprime un dossier et ses sous-dossiers ; les fichiers remontent à la racine.
async fn delete_folder(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<serde_json::Value>> {
    auth.check_studio(studio)?;
    let done = sqlx::query("DELETE FROM folders WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .execute(&s.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct UploadQuery {
    name: String,
    client: Option<Uuid>,
    folder: Option<Uuid>,
    #[serde(default)]
    shared: bool,
}

#[allow(clippy::too_many_arguments)]
async fn store(
    s: &AppState,
    studio: Uuid,
    client: Option<Uuid>,
    folder: Option<Uuid>,
    name: &str,
    bytes: &[u8],
    shared: bool,
    by: &str,
    uploader: &str,
) -> ApiResult<FileOut> {
    if bytes.is_empty() {
        return Err(ApiError::BadRequest("fichier vide".into()));
    }
    if bytes.len() > library::MAX_FILE_BYTES {
        return Err(ApiError::BadRequest("fichier trop lourd (50 Mo au plus)".into()));
    }
    let name = library::sanitize_filename(name);
    let mime = library::mime_from_name(&name);
    let id = Uuid::new_v4();
    write_blob(s, studio, id, bytes).await?;
    let sha = hex::encode(Sha256::digest(bytes));
    let row: FileRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO files (id, studio_id, client_id, folder_id, name, mime, size, sha256, shared, uploaded_by, uploader_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) RETURNING {FILE_COLS}"
    )))
    .bind(id)
    .bind(studio)
    .bind(client)
    .bind(folder)
    .bind(&name)
    .bind(mime)
    .bind(bytes.len() as i64)
    .bind(sha)
    .bind(shared)
    .bind(by)
    .bind(uploader)
    .fetch_one(&s.db)
    .await
    .inspect_err(|_| {
        let p = blob_path(s, studio, id);
        tokio::spawn(async move { let _ = tokio::fs::remove_file(p).await; });
    })?;
    Ok(row.into())
}

async fn upload_studio(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Query(q): Query<UploadQuery>,
    bytes: Bytes,
) -> ApiResult<Json<FileOut>> {
    auth.check_studio(studio)?;
    check_client(&s, studio, q.client).await?;
    check_folder(&s, studio, q.client, q.folder).await?;
    let (name,): (String,) = sqlx::query_as("SELECT name FROM members WHERE id = $1").bind(auth.0.subject_id).fetch_one(&s.db).await?;
    store(&s, studio, q.client, q.folder, &q.name, &bytes, q.shared && q.client.is_some(), "studio", &name).await.map(Json)
}

#[derive(Deserialize)]
struct FileEdit {
    name: String,
    folder_id: Option<Uuid>,
    client_id: Option<Uuid>,
    shared: bool,
}

/// Renommer, ranger, partager, ou déplacer vers un client (ou vers le studio).
async fn update_file(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<FileEdit>,
) -> ApiResult<Json<FileOut>> {
    auth.check_studio(studio)?;
    let cur = load_file(&s, studio, id).await?;
    check_client(&s, studio, v.client_id).await?;
    // Changer d'espace vide le dossier ; un fichier interne n'est jamais partagé.
    let folder = if v.client_id == cur.client_id { v.folder_id } else { None };
    check_folder(&s, studio, v.client_id, folder).await?;
    let shared = v.shared && v.client_id.is_some();
    let name = library::sanitize_filename(&v.name);
    let mime = library::mime_from_name(&name);
    let row: FileRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE files SET name = $3, mime = $4, folder_id = $5, client_id = $6, shared = $7
         WHERE id = $1 AND studio_id = $2 RETURNING {FILE_COLS}"
    )))
    .bind(id)
    .bind(studio)
    .bind(name)
    .bind(mime)
    .bind(folder)
    .bind(v.client_id)
    .bind(shared)
    .fetch_one(&s.db)
    .await?;
    Ok(Json(row.into()))
}

#[derive(Deserialize)]
struct DuplicateTo {
    client_id: Option<Uuid>,
}

/// Copie un fichier vers un autre espace (ex. une ressource du studio vers un client).
async fn duplicate_file(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<DuplicateTo>,
) -> ApiResult<Json<FileOut>> {
    auth.check_studio(studio)?;
    let cur = load_file(&s, studio, id).await?;
    check_client(&s, studio, v.client_id).await?;
    let bytes = tokio::fs::read(blob_path(&s, studio, id)).await.map_err(|_| ApiError::NotFound)?;
    let (name,): (String,) = sqlx::query_as("SELECT name FROM members WHERE id = $1").bind(auth.0.subject_id).fetch_one(&s.db).await?;
    store(&s, studio, v.client_id, None, &cur.name, &bytes, false, "studio", &name).await.map(Json)
}

async fn delete_file(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<serde_json::Value>> {
    auth.check_studio(studio)?;
    let done = sqlx::query("DELETE FROM files WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .execute(&s.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    remove_blob(&s, studio, id).await;
    Ok(Json(serde_json::json!({ "ok": true })))
}

// ---------------------------------------------------------------- lecture

#[derive(Deserialize)]
struct RawQuery {
    #[serde(default)]
    download: bool,
}

/// Le client peut lire un fichier partagé, ou attaché à une version de
/// document qui lui a été publiée.
async fn client_can_read(s: &AppState, session: &Session, id: Uuid) -> ApiResult<bool> {
    let (ok,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM files WHERE id = $1 AND studio_id = $2 AND client_id = $3 AND shared)
             OR EXISTS (SELECT 1 FROM document_versions v JOIN documents d ON d.id = v.document_id
                        WHERE v.file_id = $1 AND d.studio_id = $2 AND d.client_id = $3)
             OR EXISTS (SELECT 1 FROM canvases k, jsonb_array_elements(k.doc->'items') it
                        WHERE k.studio_id = $2 AND k.client_id = $3 AND k.shared
                          AND it->>'src' = '/api/files/' || $1::text || '/raw')",
    )
    .bind(id)
    .bind(session.studio_id)
    .bind(session.subject_id)
    .fetch_one(&s.db)
    .await?;
    Ok(ok)
}

async fn raw_file(
    State(s): State<AppState>,
    session: Session,
    Path(id): Path<Uuid>,
    Query(q): Query<RawQuery>,
) -> ApiResult<Response> {
    let row = load_file(&s, session.studio_id, id).await?;
    if session.kind == Kind::Client && !client_can_read(&s, &session, id).await? {
        return Err(ApiError::NotFound);
    }
    let bytes = tokio::fs::read(blob_path(&s, session.studio_id, id)).await.map_err(|_| ApiError::NotFound)?;
    let inline = !q.download && library::inline_safe(&row.mime);
    let ascii: String = row.name.chars().map(|c| if c.is_ascii_alphanumeric() || ".-_ ".contains(c) { c } else { '_' }).collect();
    let encoded: String = row.name.bytes().map(|b| {
        if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }
    }).collect();
    let disposition = format!(
        "{}; filename=\"{}\"; filename*=UTF-8''{}",
        if inline { "inline" } else { "attachment" },
        ascii,
        encoded
    );
    let mut res = Body::from(bytes).into_response();
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(if inline { &row.mime } else { "application/octet-stream" }).unwrap_or(HeaderValue::from_static("application/octet-stream")));
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_str(&disposition).unwrap_or(HeaderValue::from_static("attachment")));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=300"));
    // Le lecteur PDF du navigateur refuse de s'ouvrir dans un contexte « sandbox ».
    let csp = if row.mime == "application/pdf" && inline {
        "default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; object-src 'self'"
    } else {
        "default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'; sandbox"
    };
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(csp));
    Ok(res)
}

// ---------------------------------------------------------------- côté client

async fn room_library(State(s): State<AppState>, ClientSession(c): ClientSession) -> ApiResult<Json<LibraryOut>> {
    let mut out = list_scope(&s, c.studio_id, Some(c.subject_id), true).await?;
    // Seuls les dossiers qui contiennent (même indirectement) un fichier partagé.
    let mut keep: std::collections::HashSet<Uuid> = out.files.iter().filter_map(|f| f.row.folder_id).collect();
    loop {
        let parents: Vec<Uuid> = out
            .folders
            .iter()
            .filter(|f| keep.contains(&f.id))
            .filter_map(|f| f.parent_id)
            .filter(|p| !keep.contains(p))
            .collect();
        if parents.is_empty() {
            break;
        }
        keep.extend(parents);
    }
    out.folders.retain(|f| keep.contains(&f.id));
    Ok(Json(out))
}

#[derive(Deserialize)]
struct ClientUpload {
    name: String,
}

/// Le client dépose un fichier (logo, brief, photos) : il est partagé d'office.
async fn upload_client(
    State(s): State<AppState>,
    ClientSession(c): ClientSession,
    Query(q): Query<ClientUpload>,
    bytes: Bytes,
) -> ApiResult<Json<FileOut>> {
    let (name,): (String,) = sqlx::query_as("SELECT name FROM clients WHERE id = $1").bind(c.subject_id).fetch_one(&s.db).await?;
    let file = store(&s, c.studio_id, Some(c.subject_id), None, &q.name, &bytes, true, "client", &name).await?;
    let mut tx = s.db.begin().await?;
    crate::room::insert_message(&mut tx, c.studio_id, c.subject_id, "client", &name, &format!("📎 Fichier déposé dans la bibliothèque : {}", file.row.name)).await?;
    tx.commit().await?;
    Ok(Json(file))
}
