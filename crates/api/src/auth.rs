//! Authentification par code e-mail (membres du studio et clients) et
//! sessions par cookie HttpOnly.

use axum::{
    Json, Router,
    extract::{FromRef, FromRequestParts, State},
    http::request::Parts,
    routing::{get, post},
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::{Duration, Utc};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    AppState,
    error::{ApiError, ApiResult},
};

pub const COOKIE: &str = "studio_session";
const CODE_TTL_MIN: i64 = 10;
const MAX_ATTEMPTS: i32 = 5;
const SESSION_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Member,
    Client,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Member => "member",
            Kind::Client => "client",
        }
    }
}

fn sha256_hex(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

fn new_code() -> String {
    format!("{:06}", rand::rng().random_range(0..1_000_000u32))
}

fn new_token() -> String {
    let bytes: [u8; 32] = rand::rng().random();
    hex::encode(bytes)
}

fn normalize_email(e: &str) -> String {
    e.trim().to_lowercase()
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/auth/signup", post(signup))
        .route("/api/auth/request-code", post(request_code))
        .route("/api/auth/verify", post(verify))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/me", get(me))
}

// ---------- Inscription d'un studio ----------

#[derive(Deserialize)]
struct Signup {
    studio_name: String,
    slug: String,
    name: String,
    email: String,
}

async fn signup(State(s): State<AppState>, Json(input): Json<Signup>) -> ApiResult<Json<serde_json::Value>> {
    let email = normalize_email(&input.email);
    let slug = input.slug.trim().to_lowercase();
    if input.studio_name.trim().is_empty() || input.name.trim().is_empty() || !email.contains('@') {
        return Err(ApiError::BadRequest("nom du studio, nom et e-mail obligatoires".into()));
    }
    if slug.is_empty() || !slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(ApiError::BadRequest("identifiant de studio invalide".into()));
    }
    let mut tx = s.db.begin().await?;
    let studio_id = Uuid::new_v4();
    sqlx::query("INSERT INTO studios (id, name, slug) VALUES ($1, $2, $3)")
        .bind(studio_id)
        .bind(input.studio_name.trim())
        .bind(&slug)
        .execute(&mut *tx)
        .await?;
    let member_id = Uuid::new_v4();
    sqlx::query("INSERT INTO members (id, studio_id, email, name, role) VALUES ($1, $2, $3, $4, 'owner')")
        .bind(member_id)
        .bind(studio_id)
        .bind(&email)
        .bind(input.name.trim())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    send_code(&s, Kind::Member, member_id, &email, input.studio_name.trim()).await?;
    Ok(Json(serde_json::json!({ "sent": true })))
}

// ---------- Demande de code ----------

#[derive(Deserialize)]
struct RequestCode {
    email: String,
    kind: Kind,
    /// Studio visé, obligatoire pour un client (un même e-mail peut être
    /// client de plusieurs studios). Facultatif pour un membre.
    studio_slug: Option<String>,
}

/// Répond toujours `sent: true`, même si l'e-mail est inconnu, pour ne pas
/// révéler qui a un compte.
async fn request_code(State(s): State<AppState>, Json(input): Json<RequestCode>) -> ApiResult<Json<serde_json::Value>> {
    let email = normalize_email(&input.email);
    let slug = input.studio_slug.as_deref().map(|x| x.trim().to_lowercase());
    let subject: Option<(Uuid, String)> = match input.kind {
        Kind::Member => sqlx::query_as(
            "SELECT m.id, st.name FROM members m JOIN studios st ON st.id = m.studio_id
             WHERE lower(m.email) = $1 AND ($2::text IS NULL OR st.slug = $2)
             ORDER BY m.created_at LIMIT 1",
        )
        .bind(&email)
        .bind(&slug)
        .fetch_optional(&s.db)
        .await?,
        Kind::Client => match &slug {
            None => None,
            Some(slug) => sqlx::query_as(
                "SELECT c.id, st.name FROM clients c JOIN studios st ON st.id = c.studio_id
                 WHERE lower(c.email) = $1 AND st.slug = $2",
            )
            .bind(&email)
            .bind(slug)
            .fetch_optional(&s.db)
            .await?,
        },
    };
    if let Some((id, studio_name)) = subject {
        send_code(&s, input.kind, id, &email, &studio_name).await?;
    }
    Ok(Json(serde_json::json!({ "sent": true })))
}

async fn send_code(s: &AppState, kind: Kind, subject: Uuid, email: &str, studio_name: &str) -> ApiResult<()> {
    // Un seul code actif à la fois par personne.
    sqlx::query("UPDATE login_codes SET consumed_at = now() WHERE kind = $1 AND subject_id = $2 AND consumed_at IS NULL")
        .bind(kind.as_str())
        .bind(subject)
        .execute(&s.db)
        .await?;
    let code = new_code();
    sqlx::query(
        "INSERT INTO login_codes (id, kind, subject_id, code_hash, expires_at) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(kind.as_str())
    .bind(subject)
    .bind(sha256_hex(&code))
    .bind(Utc::now() + Duration::minutes(CODE_TTL_MIN))
    .execute(&s.db)
    .await?;
    s.mailer
        .send(
            email,
            &format!("Votre code de connexion {studio_name}"),
            &format!("Votre code : {code}\n\nIl expire dans {CODE_TTL_MIN} minutes."),
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "envoi du code impossible");
            ApiError::BadRequest("envoi de l'e-mail impossible".into())
        })
}

// ---------- Vérification ----------

const VERIFY_MEMBER_SQL: &str = "SELECT lc.id, lc.attempts, lc.code_hash, t.id, t.studio_id
     FROM login_codes lc
     JOIN members t ON t.id = lc.subject_id
     JOIN studios st ON st.id = t.studio_id
     WHERE lc.kind = $1 AND lower(t.email) = $2 AND ($3::text IS NULL OR st.slug = $3)
       AND lc.consumed_at IS NULL AND lc.expires_at > now()
     ORDER BY lc.created_at DESC LIMIT 1";

const VERIFY_CLIENT_SQL: &str = "SELECT lc.id, lc.attempts, lc.code_hash, t.id, t.studio_id
     FROM login_codes lc
     JOIN clients t ON t.id = lc.subject_id
     JOIN studios st ON st.id = t.studio_id
     WHERE lc.kind = $1 AND lower(t.email) = $2 AND ($3::text IS NULL OR st.slug = $3)
       AND lc.consumed_at IS NULL AND lc.expires_at > now()
     ORDER BY lc.created_at DESC LIMIT 1";

#[derive(Deserialize)]
struct Verify {
    email: String,
    code: String,
    kind: Kind,
    studio_slug: Option<String>,
}

async fn verify(State(s): State<AppState>, jar: CookieJar, Json(input): Json<Verify>) -> ApiResult<(CookieJar, Json<Me>)> {
    let email = normalize_email(&input.email);
    let slug = input.studio_slug.as_deref().map(|x| x.trim().to_lowercase());
    let invalid = || ApiError::Unauthorized("code invalide ou expiré".into());

    // Dernier code actif de cette personne.
    let sql = match input.kind {
        Kind::Member => VERIFY_MEMBER_SQL,
        Kind::Client => VERIFY_CLIENT_SQL,
    };
    let row: Option<(Uuid, i32, String, Uuid, Uuid)> = sqlx::query_as(sql)
    .bind(input.kind.as_str())
    .bind(&email)
    .bind(&slug)
    .fetch_optional(&s.db)
    .await?;
    let (code_id, attempts, code_hash, subject_id, studio_id) = row.ok_or_else(invalid)?;

    if attempts >= MAX_ATTEMPTS {
        return Err(invalid());
    }
    if sha256_hex(input.code.trim()) != code_hash {
        sqlx::query("UPDATE login_codes SET attempts = attempts + 1 WHERE id = $1")
            .bind(code_id)
            .execute(&s.db)
            .await?;
        return Err(invalid());
    }
    sqlx::query("UPDATE login_codes SET consumed_at = now() WHERE id = $1")
        .bind(code_id)
        .execute(&s.db)
        .await?;

    let token = new_token();
    sqlx::query(
        "INSERT INTO sessions (token_hash, kind, subject_id, studio_id, expires_at) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(sha256_hex(&token))
    .bind(input.kind.as_str())
    .bind(subject_id)
    .bind(studio_id)
    .bind(Utc::now() + Duration::days(SESSION_DAYS))
    .execute(&s.db)
    .await?;

    let session = Session { kind: input.kind, subject_id, studio_id };
    let me = load_me(&s, &session).await?;
    let cookie = Cookie::build((COOKIE, token))
        .http_only(true)
        .secure(s.secure_cookies)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(time::Duration::days(SESSION_DAYS))
        .build();
    Ok((jar.add(cookie), Json(me)))
}

async fn logout(State(s): State<AppState>, jar: CookieJar) -> ApiResult<CookieJar> {
    if let Some(c) = jar.get(COOKIE) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(sha256_hex(c.value()))
            .execute(&s.db)
            .await?;
    }
    Ok(jar.remove(Cookie::build(COOKIE).path("/")))
}

// ---------- Session courante ----------

#[derive(Debug, Clone)]
pub struct Session {
    pub kind: Kind,
    pub subject_id: Uuid,
    pub studio_id: Uuid,
}

impl<S> FromRequestParts<S> for Session
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app = AppState::from_ref(state);
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar
            .get(COOKIE)
            .map(|c| c.value().to_string())
            .ok_or_else(|| ApiError::Unauthorized("connexion requise".into()))?;
        let row: Option<(String, Uuid, Uuid)> = sqlx::query_as(
            "SELECT kind, subject_id, studio_id FROM sessions WHERE token_hash = $1 AND expires_at > now()",
        )
        .bind(sha256_hex(&token))
        .fetch_optional(&app.db)
        .await?;
        let (kind, subject_id, studio_id) =
            row.ok_or_else(|| ApiError::Unauthorized("session expirée".into()))?;
        let kind = if kind == "member" { Kind::Member } else { Kind::Client };
        Ok(Session { kind, subject_id, studio_id })
    }
}

/// Session d'un membre du studio. Refuse les clients.
#[derive(Debug, Clone)]
pub struct MemberSession(pub Session);

impl<S> FromRequestParts<S> for MemberSession
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let s = Session::from_request_parts(parts, state).await?;
        if s.kind != Kind::Member {
            return Err(ApiError::Forbidden);
        }
        Ok(MemberSession(s))
    }
}

impl MemberSession {
    /// Vérifie que la ressource demandée appartient au studio de la session.
    pub fn check_studio(&self, studio: Uuid) -> ApiResult<()> {
        if self.0.studio_id == studio { Ok(()) } else { Err(ApiError::Forbidden) }
    }
}

#[derive(Serialize)]
pub struct Me {
    kind: Kind,
    id: Uuid,
    name: String,
    email: String,
    studio: StudioRef,
}

#[derive(Serialize, sqlx::FromRow)]
struct StudioRef {
    id: Uuid,
    name: String,
    slug: String,
}

async fn load_me(s: &AppState, session: &Session) -> ApiResult<Me> {
    let sql = match session.kind {
        Kind::Member => "SELECT name, email FROM members WHERE id = $1",
        Kind::Client => "SELECT name, email FROM clients WHERE id = $1",
    };
    let (name, email): (String, String) =
        sqlx::query_as(sql)
            .bind(session.subject_id)
            .fetch_one(&s.db)
            .await?;
    let studio: StudioRef = sqlx::query_as("SELECT id, name, slug FROM studios WHERE id = $1")
        .bind(session.studio_id)
        .fetch_one(&s.db)
        .await?;
    Ok(Me { kind: session.kind, id: session.subject_id, name, email, studio })
}

async fn me(State(s): State<AppState>, session: Session) -> ApiResult<Json<Me>> {
    load_me(&s, &session).await.map(Json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_six_digits_and_tokens_are_random() {
        for _ in 0..100 {
            let c = new_code();
            assert_eq!(c.len(), 6);
            assert!(c.chars().all(|ch| ch.is_ascii_digit()));
        }
        assert_ne!(new_token(), new_token());
        assert_eq!(new_token().len(), 64);
    }
}
