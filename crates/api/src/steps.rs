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
        if let Err(e) = crate::finance::reminders_tick(&state).await {
            tracing::warn!(error = %e, "échec du passage des relances");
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

/// Termine un step (s'il n'est ni verrouillé ni déjà fini) et déclenche la
/// suite du process. Retourne `false` si le step n'était pas à faire.
pub async fn complete_step(tx: &mut Transaction<'_, Postgres>, project_id: Uuid, key: &str) -> ApiResult<bool> {
    let (process,): (serde_json::Value,) =
        sqlx::query_as("SELECT process FROM projects WHERE id = $1 FOR UPDATE")
            .bind(project_id)
            .fetch_one(&mut **tx)
            .await?;
    let r = sqlx::query(
        "UPDATE project_steps SET status = 'done', finished_at = now(), updated_at = now()
         WHERE project_id = $1 AND key = $2 AND status IN ('ready', 'in_progress')",
    )
    .bind(project_id)
    .bind(key)
    .execute(&mut **tx)
    .await?;
    if r.rows_affected() == 0 {
        return Ok(false);
    }
    let template: ProcessTemplate = serde_json::from_value(process)?;
    unlock_ready_steps(tx, project_id, &template).await?;
    Ok(true)
}

/// Termine le premier step ouvert d'une nature donnée (contrat signé,
/// facture payée...). Sans effet si aucun step de ce type n'est ouvert.
pub async fn complete_first_of_kind(
    tx: &mut Transaction<'_, Postgres>,
    project_id: Uuid,
    kind: studio_core::process::StepKind,
) -> ApiResult<Option<String>> {
    let (process,): (serde_json::Value,) = sqlx::query_as("SELECT process FROM projects WHERE id = $1")
        .bind(project_id)
        .fetch_one(&mut **tx)
        .await?;
    let template: ProcessTemplate = serde_json::from_value(process)?;
    let open: Vec<(String,)> = sqlx::query_as(
        "SELECT key FROM project_steps WHERE project_id = $1 AND status IN ('ready', 'in_progress') ORDER BY position",
    )
    .bind(project_id)
    .fetch_all(&mut **tx)
    .await?;
    let key = open
        .into_iter()
        .map(|(k,)| k)
        .find(|k| template.steps.iter().any(|t| &t.key == k && t.kind == kind));
    if let Some(k) = &key {
        complete_step(tx, project_id, k).await?;
    }
    Ok(key)
}
