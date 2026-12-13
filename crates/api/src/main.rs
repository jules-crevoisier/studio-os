use std::net::SocketAddr;

use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

mod artifacts;
mod auth;
mod boards;
mod canvas;
mod brandhub;
mod documents;
mod error;
mod finance;
mod forms;
mod images;
mod library;
mod mail;
mod paperwork;
mod processes;
mod room;
mod routes;
mod steps;
mod stripe;
mod work;

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub mailer: mail::SharedMailer,
    /// Client HTTP sortant (recherche d'images).
    pub http: reqwest::Client,
    /// Adresse publique de l'app web, pour les liens des e-mails.
    pub public_url: String,
    /// Dossier des fichiers de la bibliothèque.
    pub files_dir: std::path::PathBuf,
    /// Cookies `Secure` (désactivé seulement en dev HTTP local).
    pub secure_cookies: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://studio:studio@localhost:5432/studio".into());
    let db = PgPoolOptions::new().max_connections(20).connect(&url).await?;
    sqlx::migrate!("./migrations").run(&db).await?;

    let secure_cookies = std::env::var("INSECURE_COOKIES").is_err();
    let state = AppState {
        db,
        mailer: std::sync::Arc::new(mail::LogMailer),
        http: reqwest::Client::builder()
            .user_agent("studio-os/0.1")
            .timeout(std::time::Duration::from_secs(10))
            .build()?,
        public_url: std::env::var("APP_URL")
            .unwrap_or_else(|_| "http://localhost:5173".into())
            .trim_end_matches('/')
            .to_string(),
        files_dir: std::env::var("FILES_DIR").unwrap_or_else(|_| "./data/files".into()).into(),
        secure_cookies,
    };
    tokio::spawn(steps::delay_ticker(state.clone()));

    let addr: SocketAddr = std::env::var("BIND")
        .unwrap_or_else(|_| "0.0.0.0:8080".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("API en écoute sur {addr}");
    axum::serve(listener, routes::router(state)).await?;
    Ok(())
}
