//! Brand Hub : création (pré-rempli depuis le projet), édition, publication
//! pour le client et par lien public, avec mot de passe facultatif.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use studio_core::{
    brandhub::{self, HubDoc, Seed},
    forms::Profile,
    moodboard,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::MemberSession,
    error::{ApiError, ApiResult},
    room::ClientSession,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/studios/{studio}/clients/{client}/brand-hub",
            get(get_hub).post(create_hub).put(save_hub),
        )
        .route("/api/studios/{studio}/clients/{client}/brand-hub/publish", post(publish))
        .route("/api/studios/{studio}/clients/{client}/brand-hub/unpublish", post(unpublish))
        .route("/api/room/brand-hub", get(room_hub))
        .route("/api/public/brand/{token}", get(public_hub))
}

fn random_hex(n: usize) -> String {
    let bytes: Vec<u8> = (0..n).map(|_| rand::rng().random()).collect();
    hex::encode(bytes)
}

fn hash_password(salt: &str, password: &str) -> String {
    hex::encode(Sha256::digest(format!("{salt}:{password}").as_bytes()))
}

#[derive(Serialize)]
struct Hub {
    brand_name: String,
    doc: HubDoc,
    status: String,
    token: String,
    has_password: bool,
    published_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
    /// Fiche texte de la marque, prête à donner à une IA.
    ai_brief: String,
}

#[derive(sqlx::FromRow)]
struct HubRow {
    brand_name: String,
    doc: serde_json::Value,
    status: String,
    token: String,
    password_salt: Option<String>,
    password_hash: Option<String>,
    published_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
}

impl HubRow {
    fn into_hub(self, studio_view: bool) -> ApiResult<Hub> {
        let doc: HubDoc = serde_json::from_value(self.doc)?;
        Ok(Hub {
            ai_brief: brandhub::ai_brief(&self.brand_name, &doc),
            brand_name: self.brand_name,
            doc,
            status: self.status,
            // Le lien n'est donné qu'au studio, qui choisit de le partager.
            token: if studio_view { self.token } else { String::new() },
            has_password: self.password_hash.is_some(),
            published_at: self.published_at,
            updated_at: self.updated_at,
        })
    }
}

const HUB_COLS: &str = "brand_name, doc, status, token, password_salt, password_hash, published_at, updated_at";

async fn load(s: &AppState, studio: Uuid, client: Uuid) -> ApiResult<HubRow> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {HUB_COLS} FROM brand_hubs WHERE studio_id = $1 AND client_id = $2"
    )))
    .bind(studio)
    .bind(client)
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError::NotFound)
}

async fn get_hub(State(s): State<AppState>, auth: MemberSession, Path((studio, client)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Hub>> {
    auth.check_studio(studio)?;
    load(&s, studio, client).await?.into_hub(true).map(Json)
}

/// Crée le Brand Hub du client, pré-rempli avec la direction choisie sur son
/// moodboard, son profil de marque et les images qu'il a aimées.
async fn create_hub(State(s): State<AppState>, auth: MemberSession, Path((studio, client)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Hub>> {
    auth.check_studio(studio)?;
    let (name, company): (String, Option<String>) =
        sqlx::query_as("SELECT name, company FROM clients WHERE id = $1 AND studio_id = $2")
            .bind(client)
            .bind(studio)
            .fetch_optional(&s.db)
            .await?
            .ok_or(ApiError::NotFound)?;
    let brand = company.filter(|c| !c.trim().is_empty()).unwrap_or(name);

    let board: Option<(Uuid, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, chosen_direction, project_id FROM boards
         WHERE studio_id = $1 AND client_id = $2 AND chosen_direction IS NOT NULL
         ORDER BY chosen_at DESC LIMIT 1",
    )
    .bind(studio)
    .bind(client)
    .fetch_optional(&s.db)
    .await?;
    let mut direction = None;
    let mut liked = Vec::new();
    let mut project = None;
    if let Some((board_id, key, p)) = &board {
        project = *p;
        let row: Option<(String, String, serde_json::Value, Option<serde_json::Value>)> = sqlx::query_as(
            "SELECT name, summary, palette, fonts FROM board_directions WHERE board_id = $1 AND key = $2",
        )
        .bind(board_id)
        .bind(key)
        .fetch_optional(&s.db)
        .await?;
        // On part de la direction telle que le studio l'a retouchée sur le board.
        if let (Some((name, summary, palette, fonts)), Some(mut d)) = (row, moodboard::archetype(key)) {
            d.name = name;
            d.summary = summary;
            d.palette = serde_json::from_value(palette)?;
            if let Some(f) = fonts {
                d.fonts = serde_json::from_value(f)?;
            }
            direction = Some(d);
        }
        liked = sqlx::query_as::<_, (String, Option<String>)>(
            "SELECT url, credit FROM board_items WHERE board_id = $1 AND client_vote = 'like' ORDER BY position",
        )
        .bind(board_id)
        .fetch_all(&s.db)
        .await?;
    }
    let profile: Option<(serde_json::Value,)> = sqlx::query_as(
        "SELECT f.profile FROM form_requests f JOIN projects p ON p.id = f.project_id
         WHERE f.studio_id = $1 AND p.client_id = $2 AND f.profile IS NOT NULL AND f.form_id = 'quiz-decouverte'
         ORDER BY f.submitted_at DESC LIMIT 1",
    )
    .bind(studio)
    .bind(client)
    .fetch_optional(&s.db)
    .await?;
    let profile: Option<Profile> = profile.map(|(v,)| serde_json::from_value(v)).transpose()?;

    let doc = brandhub::draft(&Seed { brand: &brand, direction: direction.as_ref(), profile: profile.as_ref(), liked });
    let r = sqlx::query(
        "INSERT INTO brand_hubs (id, studio_id, client_id, project_id, brand_name, doc, token)
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (client_id) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(studio)
    .bind(client)
    .bind(project)
    .bind(&brand)
    .bind(serde_json::to_value(&doc)?)
    .bind(random_hex(24))
    .execute(&s.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::Conflict("ce client a déjà un Brand Hub".into()));
    }
    load(&s, studio, client).await?.into_hub(true).map(Json)
}

#[derive(Deserialize)]
struct Save {
    brand_name: String,
    doc: HubDoc,
}

async fn save_hub(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, client)): Path<(Uuid, Uuid)>,
    Json(v): Json<Save>,
) -> ApiResult<Json<Hub>> {
    auth.check_studio(studio)?;
    let brand = v.brand_name.trim();
    if brand.is_empty() || brand.chars().count() > 80 {
        return Err(ApiError::BadRequest("nom de marque vide ou trop long".into()));
    }
    brandhub::validate(&v.doc).map_err(ApiError::BadRequest)?;
    let r = sqlx::query(
        "UPDATE brand_hubs SET brand_name = $3, doc = $4, updated_at = now() WHERE studio_id = $1 AND client_id = $2",
    )
    .bind(studio)
    .bind(client)
    .bind(brand)
    .bind(serde_json::to_value(&v.doc)?)
    .execute(&s.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    load(&s, studio, client).await?.into_hub(true).map(Json)
}

#[derive(Deserialize)]
struct Publish {
    /// Mot de passe du lien public ; vide ou absent pour un lien ouvert.
    password: Option<String>,
}

async fn publish(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, client)): Path<(Uuid, Uuid)>,
    Json(v): Json<Publish>,
) -> ApiResult<Json<Hub>> {
    auth.check_studio(studio)?;
    let password = v.password.as_deref().map(str::trim).filter(|p| !p.is_empty());
    if password.is_some_and(|p| p.chars().count() < 4 || p.len() > 200) {
        return Err(ApiError::BadRequest("mot de passe : 4 caractères au moins".into()));
    }
    let (salt, hash) = match password {
        Some(p) => {
            let salt = random_hex(16);
            let hash = hash_password(&salt, p);
            (Some(salt), Some(hash))
        }
        None => (None, None),
    };
    let r = sqlx::query(
        "UPDATE brand_hubs SET status = 'published', published_at = COALESCE(published_at, now()),
                password_salt = $3, password_hash = $4, updated_at = now()
         WHERE studio_id = $1 AND client_id = $2",
    )
    .bind(studio)
    .bind(client)
    .bind(salt)
    .bind(hash)
    .execute(&s.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    load(&s, studio, client).await?.into_hub(true).map(Json)
}

async fn unpublish(State(s): State<AppState>, auth: MemberSession, Path((studio, client)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Hub>> {
    auth.check_studio(studio)?;
    sqlx::query("UPDATE brand_hubs SET status = 'draft', updated_at = now() WHERE studio_id = $1 AND client_id = $2")
        .bind(studio)
        .bind(client)
        .execute(&s.db)
        .await?;
    load(&s, studio, client).await?.into_hub(true).map(Json)
}

/// Le Brand Hub publié est-il disponible pour ce client ?
pub async fn published_for(s: &AppState, studio: Uuid, client: Uuid) -> ApiResult<bool> {
    let r: Option<(String,)> = sqlx::query_as("SELECT status FROM brand_hubs WHERE studio_id = $1 AND client_id = $2")
        .bind(studio)
        .bind(client)
        .fetch_optional(&s.db)
        .await?;
    Ok(matches!(r, Some((st,)) if st == "published"))
}

async fn room_hub(State(s): State<AppState>, ClientSession(c): ClientSession) -> ApiResult<Json<Hub>> {
    let row = load(&s, c.studio_id, c.subject_id).await?;
    if row.status != "published" {
        return Err(ApiError::NotFound);
    }
    row.into_hub(false).map(Json)
}

/// Lien public. Avec mot de passe : il se passe dans l'en-tête `x-brand-password`.
async fn public_hub(State(s): State<AppState>, headers: HeaderMap, Path(token): Path<String>) -> ApiResult<Json<Hub>> {
    if token.len() != 48 {
        return Err(ApiError::NotFound);
    }
    let row: HubRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {HUB_COLS} FROM brand_hubs WHERE token = $1 AND status = 'published'"
    )))
    .bind(&token)
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    if let (Some(salt), Some(hash)) = (&row.password_salt, &row.password_hash) {
        let given = headers.get("x-brand-password").and_then(|h| h.to_str().ok()).unwrap_or("");
        if hash_password(salt, given.trim()) != *hash {
            return Err(ApiError::Unauthorized("mot de passe requis".into()));
        }
    }
    row.into_hub(false).map(Json)
}
