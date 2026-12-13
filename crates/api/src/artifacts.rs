//! Artefacts : prototypes HTML et liens intégrés, rangés côté studio ou chez
//! un client, partagés explicitement. Le contenu est servi sous une adresse à
//! jeton (`/api/a/{id}/{jeton}/…`) avec une CSP `sandbox` : la page tourne
//! dans une origine opaque et ne peut ni lire les cookies ni appeler l'API
//! au nom de la personne connectée.

use std::{
    io::{Cursor, Read},
    path::PathBuf,
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use studio_core::{artifacts as core, library};
use uuid::Uuid;

use crate::{
    AppState,
    auth::MemberSession,
    error::{ApiError, ApiResult},
    room::ClientSession,
};

pub fn router() -> Router<AppState> {
    let limit = DefaultBodyLimit::max(library::MAX_FILE_BYTES + 1024);
    Router::new()
        .route("/api/studios/{studio}/artifacts", get(list).post(upload).layer(limit.clone()))
        .route("/api/studios/{studio}/artifacts/link", post(create_link))
        .route("/api/studios/{studio}/artifacts/{id}", get(get_one).put(update).delete(remove))
        .route("/api/studios/{studio}/artifacts/{id}/content", post(replace_content).layer(limit))
        .route("/api/room/artifacts", get(room_list))
        .route("/api/a/{id}/{token}", get(redirect_root))
        .route("/api/a/{id}/{token}/", get(serve_root))
        .route("/api/a/{id}/{token}/{*path}", get(serve))
}

fn new_token() -> String {
    let b: [u8; 16] = rand::rng().random();
    hex::encode(b)
}

#[derive(Serialize, sqlx::FromRow)]
struct Row {
    id: Uuid,
    client_id: Option<Uuid>,
    title: String,
    kind: String,
    url: Option<String>,
    entry: Option<String>,
    files: i32,
    size: i64,
    #[serde(skip)]
    token: String,
    shared: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct Artifact {
    #[serde(flatten)]
    row: Row,
    /// Adresse à afficher dans un cadre (prototype servi ou intégration).
    view_url: String,
    /// Le lien d'origine est un fichier Figma.
    figma: bool,
}

impl From<Row> for Artifact {
    fn from(row: Row) -> Self {
        let (view_url, figma) = match row.kind.as_str() {
            "link" => {
                let url = row.url.clone().unwrap_or_default();
                let figma = matches!(library::check_link(&url), Ok(library::LinkKind::Figma));
                (core::embed_url(&url, figma), figma)
            }
            _ => (format!("/api/a/{}/{}/{}", row.id, row.token, row.entry.as_deref().unwrap_or("index.html")), false),
        };
        Artifact { row, view_url, figma }
    }
}

const COLS: &str = "id, client_id, title, kind, url, entry, files, size, token, shared, created_at, updated_at";

async fn load(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<Row> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {COLS} FROM artifacts WHERE id = $1 AND studio_id = $2")))
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)
}

fn dir(s: &AppState, studio: Uuid, id: Uuid) -> PathBuf {
    s.files_dir.join(studio.to_string()).join("artifacts").join(id.to_string())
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

// ---------------------------------------------------------------- contenu

struct Unpacked {
    kind: &'static str,
    entry: String,
    files: Vec<(String, Vec<u8>)>,
}

/// Fichier HTML seul ou archive zip (chemins nettoyés, tailles bornées).
fn unpack(name: &str, bytes: &[u8]) -> ApiResult<Unpacked> {
    let lower = name.to_lowercase();
    if lower.ends_with(".html") || lower.ends_with(".htm") {
        if bytes.is_empty() {
            return Err(ApiError::BadRequest("fichier vide".into()));
        }
        return Ok(Unpacked { kind: "html", entry: "index.html".into(), files: vec![("index.html".into(), bytes.to_vec())] });
    }
    if !lower.ends_with(".zip") {
        return Err(ApiError::BadRequest("envoyez un fichier .html ou une archive .zip".into()));
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| ApiError::BadRequest("archive zip illisible".into()))?;
    if zip.len() > core::MAX_BUNDLE_FILES {
        return Err(ApiError::BadRequest(format!("archive trop grande (plus de {} fichiers)", core::MAX_BUNDLE_FILES)));
    }
    let mut files = Vec::new();
    let mut total: u64 = 0;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|_| ApiError::BadRequest("archive zip illisible".into()))?;
        if !f.is_file() {
            continue;
        }
        let Ok(name) = f.name().map(|n| n.to_string()) else { continue };
        let Some(path) = core::clean_path(&name) else { continue };
        // Lecture bornée : la taille annoncée dans l'archive peut mentir.
        let room = core::MAX_BUNDLE_BYTES - total;
        let mut buf = Vec::new();
        (&mut f).take(room + 1).read_to_end(&mut buf).map_err(|_| ApiError::BadRequest("archive zip illisible".into()))?;
        total += buf.len() as u64;
        if total > core::MAX_BUNDLE_BYTES {
            return Err(ApiError::BadRequest("archive trop lourde une fois décompressée (200 Mo au plus)".into()));
        }
        files.push((path, buf));
    }
    let paths: Vec<String> = files.iter().map(|(p, _)| p.clone()).collect();
    let prefix = core::common_prefix(&paths);
    if !prefix.is_empty() {
        for (p, _) in &mut files {
            *p = p[prefix.len()..].to_string();
        }
    }
    let paths: Vec<String> = files.iter().map(|(p, _)| p.clone()).collect();
    let entry = core::pick_entry(&paths).ok_or_else(|| ApiError::BadRequest("aucune page .html dans l'archive".into()))?;
    Ok(Unpacked { kind: "bundle", entry, files })
}

/// Écrit le contenu dans un dossier neuf puis remplace l'ancien.
async fn write_content(s: &AppState, studio: Uuid, id: Uuid, u: &Unpacked) -> ApiResult<()> {
    let target = dir(s, studio, id);
    let tmp = target.with_extension("part");
    let _ = tokio::fs::remove_dir_all(&tmp).await;
    let io = |e: std::io::Error| ApiError::Internal(e.to_string());
    for (path, bytes) in &u.files {
        let p = tmp.join(path);
        if let Some(parent) = p.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(io)?;
        }
        tokio::fs::write(&p, bytes).await.map_err(io)?;
    }
    let old = target.with_extension("old");
    let _ = tokio::fs::remove_dir_all(&old).await;
    if tokio::fs::metadata(&target).await.is_ok() {
        tokio::fs::rename(&target, &old).await.map_err(io)?;
    }
    tokio::fs::rename(&tmp, &target).await.map_err(io)?;
    let _ = tokio::fs::remove_dir_all(&old).await;
    Ok(())
}

// ---------------------------------------------------------------- studio

#[derive(Deserialize)]
struct Scope {
    client: Option<Uuid>,
    /// `all` : tous les artefacts, studio et clients confondus.
    all: Option<bool>,
}

async fn list(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>, Query(q): Query<Scope>) -> ApiResult<Json<Vec<Artifact>>> {
    auth.check_studio(studio)?;
    let rows: Vec<Row> = if q.all.unwrap_or(false) {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {COLS} FROM artifacts WHERE studio_id = $1 ORDER BY updated_at DESC")))
            .bind(studio)
            .fetch_all(&s.db)
            .await?
    } else {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLS} FROM artifacts WHERE studio_id = $1 AND client_id IS NOT DISTINCT FROM $2 ORDER BY updated_at DESC"
        )))
        .bind(studio)
        .bind(q.client)
        .fetch_all(&s.db)
        .await?
    };
    Ok(Json(rows.into_iter().map(Artifact::from).collect()))
}

async fn get_one(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Artifact>> {
    auth.check_studio(studio)?;
    load(&s, studio, id).await.map(|r| Json(r.into()))
}

#[derive(Deserialize)]
struct UploadQuery {
    name: String,
    title: Option<String>,
    client: Option<Uuid>,
}

async fn upload(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Query(q): Query<UploadQuery>,
    body: Bytes,
) -> ApiResult<Json<Artifact>> {
    auth.check_studio(studio)?;
    check_client(&s, studio, q.client).await?;
    let unpacked = unpack(&q.name, &body)?;
    let default_title = q.name.rsplit_once('.').map_or(q.name.as_str(), |(b, _)| b).to_string();
    let title = clean_title(q.title.as_deref().unwrap_or(&default_title))?;
    let id = Uuid::new_v4();
    write_content(&s, studio, id, &unpacked).await?;
    let size: i64 = unpacked.files.iter().map(|(_, b)| b.len() as i64).sum();
    sqlx::query(
        "INSERT INTO artifacts (id, studio_id, client_id, title, kind, entry, files, size, token)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(studio)
    .bind(q.client)
    .bind(&title)
    .bind(unpacked.kind)
    .bind(&unpacked.entry)
    .bind(unpacked.files.len() as i32)
    .bind(size)
    .bind(new_token())
    .execute(&s.db)
    .await?;
    load(&s, studio, id).await.map(|r| Json(r.into()))
}

#[derive(Deserialize)]
struct ContentQuery {
    name: String,
}

/// Nouvelle version du prototype : même adresse, même partage.
async fn replace_content(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Query(q): Query<ContentQuery>,
    body: Bytes,
) -> ApiResult<Json<Artifact>> {
    auth.check_studio(studio)?;
    let row = load(&s, studio, id).await?;
    if row.kind == "link" {
        return Err(ApiError::BadRequest("un lien n'a pas de contenu à remplacer".into()));
    }
    let unpacked = unpack(&q.name, &body)?;
    write_content(&s, studio, id, &unpacked).await?;
    let size: i64 = unpacked.files.iter().map(|(_, b)| b.len() as i64).sum();
    sqlx::query("UPDATE artifacts SET kind = $3, entry = $4, files = $5, size = $6, updated_at = now() WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .bind(unpacked.kind)
        .bind(&unpacked.entry)
        .bind(unpacked.files.len() as i32)
        .bind(size)
        .execute(&s.db)
        .await?;
    load(&s, studio, id).await.map(|r| Json(r.into()))
}

#[derive(Deserialize)]
struct NewLink {
    title: String,
    url: String,
    client_id: Option<Uuid>,
}

async fn create_link(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>, Json(v): Json<NewLink>) -> ApiResult<Json<Artifact>> {
    auth.check_studio(studio)?;
    check_client(&s, studio, v.client_id).await?;
    library::check_link(&v.url).map_err(|e| ApiError::BadRequest(e.into()))?;
    let title = clean_title(&v.title)?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO artifacts (id, studio_id, client_id, title, kind, url, token) VALUES ($1, $2, $3, $4, 'link', $5, $6)")
        .bind(id)
        .bind(studio)
        .bind(v.client_id)
        .bind(&title)
        .bind(v.url.trim())
        .bind(new_token())
        .execute(&s.db)
        .await?;
    load(&s, studio, id).await.map(|r| Json(r.into()))
}

#[derive(Deserialize)]
struct Patch {
    title: Option<String>,
    shared: Option<bool>,
    /// Déplacer : `null` = ressources du studio.
    #[serde(default, with = "double_option")]
    client_id: Option<Option<Uuid>>,
    url: Option<String>,
    /// Nouvelle adresse de partage : l'ancienne cesse de fonctionner.
    #[serde(default)]
    new_link: bool,
}

mod double_option {
    use serde::{Deserialize, Deserializer};
    pub fn deserialize<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de>,
    {
        Option::<T>::deserialize(d).map(Some)
    }
}

async fn update(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>, Json(p): Json<Patch>) -> ApiResult<Json<Artifact>> {
    auth.check_studio(studio)?;
    let row = load(&s, studio, id).await?;
    let title = match &p.title {
        Some(t) => clean_title(t)?,
        None => row.title.clone(),
    };
    let client = p.client_id.unwrap_or(row.client_id);
    check_client(&s, studio, client).await?;
    // Changer de client retire le partage ; un artefact du studio n'est jamais partagé.
    let moved = client != row.client_id;
    let shared = client.is_some() && !moved && p.shared.unwrap_or(row.shared);
    let url = match (&p.url, row.kind.as_str()) {
        (Some(u), "link") => {
            library::check_link(u).map_err(|e| ApiError::BadRequest(e.into()))?;
            Some(u.trim().to_string())
        }
        (Some(_), _) => return Err(ApiError::BadRequest("seul un lien a une adresse".into())),
        (None, _) => row.url.clone(),
    };
    let token = if p.new_link { new_token() } else { row.token.clone() };
    sqlx::query(
        "UPDATE artifacts SET title = $3, client_id = $4, shared = $5, url = $6, token = $7, updated_at = now()
         WHERE id = $1 AND studio_id = $2",
    )
    .bind(id)
    .bind(studio)
    .bind(&title)
    .bind(client)
    .bind(shared)
    .bind(&url)
    .bind(&token)
    .execute(&s.db)
    .await?;
    load(&s, studio, id).await.map(|r| Json(r.into()))
}

async fn remove(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<StatusCode> {
    auth.check_studio(studio)?;
    let gone = sqlx::query("DELETE FROM artifacts WHERE id = $1 AND studio_id = $2").bind(id).bind(studio).execute(&s.db).await?;
    if gone.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    let _ = tokio::fs::remove_dir_all(dir(&s, studio, id)).await;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- client

async fn room_list(State(s): State<AppState>, ClientSession(c): ClientSession) -> ApiResult<Json<Vec<Artifact>>> {
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLS} FROM artifacts WHERE studio_id = $1 AND client_id = $2 AND shared ORDER BY updated_at DESC"
    )))
    .bind(c.studio_id)
    .bind(c.subject_id)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows.into_iter().map(Artifact::from).collect()))
}

// ---------------------------------------------------------------- service

async fn redirect_root(Path((id, token)): Path<(Uuid, String)>) -> Redirect {
    Redirect::permanent(&format!("/api/a/{id}/{token}/"))
}

async fn serve_root(State(s): State<AppState>, Path((id, token)): Path<(Uuid, String)>) -> ApiResult<Response> {
    serve_path(&s, id, &token, None).await
}

async fn serve(State(s): State<AppState>, Path((id, token, path)): Path<(Uuid, String, String)>) -> ApiResult<Response> {
    serve_path(&s, id, &token, Some(&path)).await
}

async fn serve_path(s: &AppState, id: Uuid, token: &str, path: Option<&str>) -> ApiResult<Response> {
    if token.len() != 32 {
        return Err(ApiError::NotFound);
    }
    let row: Option<(Uuid, String, Option<String>, String)> =
        sqlx::query_as("SELECT studio_id, kind, entry, token FROM artifacts WHERE id = $1")
            .bind(id)
            .fetch_optional(&s.db)
            .await?;
    let (studio, kind, entry, expected) = row.ok_or(ApiError::NotFound)?;
    let same = expected.len() == token.len() && expected.bytes().zip(token.bytes()).fold(0u8, |a, (x, y)| a | (x ^ y)) == 0;
    if !same || kind == "link" {
        return Err(ApiError::NotFound);
    }
    let rel = match path {
        None | Some("") => entry.unwrap_or_else(|| "index.html".into()),
        Some(p) => {
            let clean = core::clean_path(p).ok_or(ApiError::NotFound)?;
            if p.ends_with('/') { format!("{clean}/index.html") } else { clean }
        }
    };
    let file = dir(s, studio, id).join(&rel);
    let bytes = tokio::fs::read(&file).await.map_err(|_| ApiError::NotFound)?;
    let mime = core::web_mime(&rel);
    let mut res = bytes.into_response();
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(mime).unwrap_or(HeaderValue::from_static("application/octet-stream")));
    // Origine opaque : pas d'accès aux cookies ni au stockage de l'app.
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("sandbox allow-scripts allow-forms allow-popups allow-modals allow-downloads"),
    );
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=60"));
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            for (name, data) in entries {
                w.start_file(*name, opts).unwrap();
                w.write_all(data).unwrap();
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn archive_nettoyee() {
        let z = make_zip(&[("proto/index.html", b"<h1>x</h1>"), ("proto/app.js", b"1"), ("proto/../../evil", b"x"), ("__MACOSX/proto/._a", b"x")]);
        let u = unpack("proto.zip", &z).unwrap();
        assert_eq!(u.kind, "bundle");
        assert_eq!(u.entry, "index.html");
        let mut names: Vec<_> = u.files.iter().map(|(p, _)| p.as_str()).collect();
        names.sort();
        assert_eq!(names, ["app.js", "index.html"]);
        assert!(unpack("x.zip", &make_zip(&[("a.css", b"x")])).is_err());
        assert!(unpack("x.pdf", b"x").is_err());
        assert_eq!(unpack("Mon proto.HTML", b"<p>").unwrap().kind, "html");
    }
}
