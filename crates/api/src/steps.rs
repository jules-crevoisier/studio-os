//! Application du moteur de process (`studio_core::process`) sur la base.

use std::collections::HashMap;

use chrono::Utc;
use sqlx::{Postgres, Transaction};
use studio_core::process::{ProcessTemplate, StepState, StepStatus, steps_to_unlock};
use uuid::Uuid;

use crate::{AppState, error::ApiResult};

/// Charge l'état des steps d'un projet, calcule ceux à déverrouiller et les
/// passe à `ready`. Retourne les clés déverrouillées.
pub async fn unlock_ready_steps(
    tx: &mut Transaction<'_, Postgres>,
    project_id: Uuid,
    template: &ProcessTemplate,
) -> ApiResult<Vec<String>> {
    let rows: Vec<(String, String, Option<chrono::DateTime<Utc>>)> = sqlx::query_as(
        "SELECT key, status, finished_at FROM project_steps WHERE project_id = $1 FOR UPDATE",
    )
    .bind(project_id)
    .fetch_all(&mut **tx)
    .await?;
    let states: HashMap<String, StepState> = rows
        .into_iter()
        .filter_map(|(k, s, f)| {
            StepStatus::parse(&s).map(|status| {
                (
                    k,
                    StepState {
                        status,
                        finished_at: f,
                    },
                )
            })
        })
        .collect();
    let keys = steps_to_unlock(template, &states, Utc::now());
    if !keys.is_empty() {
        sqlx::query(
            "UPDATE project_steps SET status = 'ready', updated_at = now()
             WHERE project_id = $1 AND key = ANY($2) AND status = 'locked'",
        )
        .bind(project_id)
        .bind(&keys)
        .execute(&mut **tx)
        .await?;
    }
    Ok(keys)
}

/// Tâche de fond : toutes les minutes, déverrouille les steps à délai
/// (relances, suivis) dont l'échéance est passée.
pub async fn delay_ticker(state: AppState) {
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
    loop {
        interval.tick().await;
        if let Err(e) = tick(&state).await {
            tracing::warn!(error = %e, "échec du passage des délais");
        }
    }
}

async fn tick(state: &AppState) -> ApiResult<()> {
    let projects: Vec<(Uuid, serde_json::Value)> = sqlx::query_as(
        "SELECT DISTINCT p.id, p.process FROM projects p
         JOIN project_steps s ON s.project_id = p.id AND s.status = 'locked'",
    )
    .fetch_all(&state.db)
    .await?;
    for (id, process) in projects {
        let template: ProcessTemplate = serde_json::from_value(process)?;
        let mut tx = state.db.begin().await?;
        let unlocked = unlock_ready_steps(&mut tx, id, &template).await?;
        tx.commit().await?;
        if !unlocked.is_empty() {
            tracing::info!(project = %id, ?unlocked, "steps déverrouillés par délai");
        }
    }
    Ok(())
}
