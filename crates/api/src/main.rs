use std::net::SocketAddr;

use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

mod error;
mod routes;
mod steps;

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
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

    let state = AppState { db };
    tokio::spawn(steps::delay_ticker(state.clone()));

    let addr: SocketAddr = std::env::var("BIND")
        .unwrap_or_else(|_| "0.0.0.0:8080".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("API en écoute sur {addr}");
    axum::serve(listener, routes::router(state)).await?;
    Ok(())
}
