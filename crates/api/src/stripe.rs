//! Paiement des factures par carte via Stripe Checkout. Chaque studio
//! renseigne sa propre clé secrète et le secret de son webhook ; l'argent va
//! directement sur son compte Stripe.

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use studio_core::stripe as core;
use uuid::Uuid;

use crate::{
    AppState,
    auth::MemberSession,
    error::{ApiError, ApiResult},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/studios/{studio}/stripe", get(get_config).put(put_config).delete(delete_config))
        .route("/api/public/invoices/{token}/checkout", post(checkout))
        .route("/api/webhooks/stripe/{studio}", post(webhook))
}

fn api_base() -> String {
    std::env::var("STRIPE_API_URL").unwrap_or_else(|_| "https://api.stripe.com".into())
}

#[derive(Serialize)]
struct Config {
    enabled: bool,
    key_hint: Option<String>,
    test_mode: bool,
    webhook_configured: bool,
    /// À coller dans Stripe > Développeurs > Webhooks.
    webhook_url: String,
}

async fn config(s: &AppState, studio: Uuid) -> ApiResult<Config> {
    let (key, wh): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT stripe_secret_key, stripe_webhook_secret FROM studios WHERE id = $1")
            .bind(studio)
            .fetch_one(&s.db)
            .await?;
    Ok(Config {
        enabled: key.is_some() && wh.is_some(),
        key_hint: key.as_deref().map(core::key_hint),
        test_mode: key.as_deref().is_some_and(|k| k.contains("_test_")),
        webhook_configured: wh.is_some(),
        webhook_url: format!("{}/api/webhooks/stripe/{studio}", s.public_url.trim_end_matches('/')),
    })
}

async fn get_config(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>) -> ApiResult<Json<Config>> {
    auth.check_studio(studio)?;
    config(&s, studio).await.map(Json)
}

#[derive(Deserialize)]
struct ConfigIn {
    /// Absent ou vide : on garde la clé déjà enregistrée.
    secret_key: Option<String>,
    webhook_secret: Option<String>,
}

async fn put_config(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(v): Json<ConfigIn>,
) -> ApiResult<Json<Config>> {
    auth.check_studio(studio)?;
    let key = v.secret_key.as_deref().map(str::trim).filter(|k| !k.is_empty());
    let wh = v.webhook_secret.as_deref().map(str::trim).filter(|k| !k.is_empty());
    if let Some(k) = key {
        if !core::valid_secret_key(k) {
            return Err(ApiError::BadRequest("clé secrète invalide : elle commence par sk_live_, sk_test_ ou rk_".into()));
        }
        // Vérifie la clé auprès de Stripe avant de l'enregistrer.
        let r = s
            .http
            .get(format!("{}/v1/balance", api_base()))
            .basic_auth(k, Some(""))
            .send()
            .await
            .map_err(|e| ApiError::BadRequest(format!("Stripe injoignable : {e}")))?;
        if r.status().as_u16() == 401 {
            return Err(ApiError::BadRequest("Stripe refuse cette clé".into()));
        }
    }
    if let Some(w) = wh {
        if !core::valid_webhook_secret(w) {
            return Err(ApiError::BadRequest("secret de webhook invalide : il commence par whsec_".into()));
        }
    }
    sqlx::query(
        "UPDATE studios SET stripe_secret_key = COALESCE($2, stripe_secret_key),
         stripe_webhook_secret = COALESCE($3, stripe_webhook_secret) WHERE id = $1",
    )
    .bind(studio)
    .bind(key)
    .bind(wh)
    .execute(&s.db)
    .await?;
    config(&s, studio).await.map(Json)
}

async fn delete_config(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>) -> ApiResult<Json<Config>> {
    auth.check_studio(studio)?;
    sqlx::query("UPDATE studios SET stripe_secret_key = NULL, stripe_webhook_secret = NULL WHERE id = $1")
        .bind(studio)
        .execute(&s.db)
        .await?;
    config(&s, studio).await.map(Json)
}

/// Le paiement par carte est-il proposé pour ce studio ?
pub async fn card_enabled(s: &AppState, studio: Uuid) -> ApiResult<bool> {
    let (on,): (bool,) = sqlx::query_as(
        "SELECT stripe_secret_key IS NOT NULL AND stripe_webhook_secret IS NOT NULL FROM studios WHERE id = $1",
    )
    .bind(studio)
    .fetch_one(&s.db)
    .await?;
    Ok(on)
}

#[derive(Serialize)]
struct CheckoutOut {
    url: String,
}

/// Le client clique sur « Payer par carte » : session Checkout pour le reste dû.
async fn checkout(State(s): State<AppState>, Path(token): Path<String>) -> ApiResult<Json<CheckoutOut>> {
    if token.len() != 48 {
        return Err(ApiError::NotFound);
    }
    #[allow(clippy::type_complexity)]
    let row: Option<(Uuid, Uuid, Option<String>, String, String, i64, i64, String, Option<String>, String)> = sqlx::query_as(
        "SELECT i.id, i.studio_id, i.number, i.status, i.currency, i.total,
                COALESCE((SELECT SUM(p.amount) FROM invoice_payments p WHERE p.invoice_id = i.id), 0)::BIGINT,
                COALESCE(st.legal_name, st.name), st.stripe_secret_key, c.email
         FROM invoices i JOIN studios st ON st.id = i.studio_id JOIN clients c ON c.id = i.client_id
         WHERE i.token = $1 AND i.status <> 'draft'",
    )
    .bind(&token)
    .fetch_optional(&s.db)
    .await?;
    let (id, studio, number, status, currency, total, paid, studio_name, key, email) = row.ok_or(ApiError::NotFound)?;
    if status != "sent" || total - paid <= 0 {
        return Err(ApiError::Conflict("cette facture est déjà réglée".into()));
    }
    let key = match (key, card_enabled(&s, studio).await?) {
        (Some(k), true) => k,
        _ => return Err(ApiError::Conflict("le paiement par carte n'est pas activé par le studio".into())),
    };
    let base = s.public_url.trim_end_matches('/');
    let label = format!("Facture {} · {studio_name}", number.unwrap_or_default());
    let success = format!("{base}/i/{token}?paiement=ok");
    let cancel = format!("{base}/i/{token}");
    let (id_s, studio_s) = (id.to_string(), studio.to_string());
    let form = core::checkout_form(&core::CheckoutParams {
        invoice_id: &id_s,
        studio_id: &studio_s,
        label: &label,
        amount: total - paid,
        currency: &currency,
        customer_email: Some(email.as_str()),
        success_url: &success,
        cancel_url: &cancel,
    });
    let r = s
        .http
        .post(format!("{}/v1/checkout/sessions", api_base()))
        .basic_auth(&key, Some(""))
        // Une session par facture et par reste dû et par heure : un double clic ne crée pas deux sessions.
        .header("Idempotency-Key", format!("{id}-{}-{}", total - paid, Utc::now().format("%Y%m%d%H")))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(core::form_encode(&form))
        .send()
        .await
        .map_err(|e| ApiError::Internal(format!("stripe: {e}")))?;
    let ok = r.status().is_success();
    let body: Value = r.json().await.map_err(|e| ApiError::Internal(format!("stripe: {e}")))?;
    if !ok {
        tracing::warn!(?body, "stripe checkout refusé");
        let msg = body["error"]["message"].as_str().unwrap_or("erreur inconnue");
        return Err(ApiError::BadRequest(format!("Stripe : {msg}")));
    }
    let url = body["url"].as_str().filter(|u| u.starts_with("https://")).ok_or(ApiError::Internal("stripe: url absente".into()))?;
    Ok(Json(CheckoutOut { url: url.into() }))
}

/// Événements Stripe : un paiement Checkout réussi devient un encaissement.
async fn webhook(
    State(s): State<AppState>,
    Path(studio): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let secret: Option<(Option<String>,)> = sqlx::query_as("SELECT stripe_webhook_secret FROM studios WHERE id = $1")
        .bind(studio)
        .fetch_optional(&s.db)
        .await?;
    let Some((Some(secret),)) = secret else { return Err(ApiError::NotFound) };
    let sig = headers.get("stripe-signature").and_then(|v| v.to_str().ok()).unwrap_or("");
    if let Err(e) = core::verify(sig, &body, &secret, Utc::now().timestamp()) {
        tracing::warn!(?e, %studio, "webhook stripe : signature refusée");
        return Err(ApiError::BadRequest("signature invalide".into()));
    }
    let ev: Value = serde_json::from_slice(&body).map_err(|_| ApiError::BadRequest("JSON invalide".into()))?;
    let kind = ev["type"].as_str().unwrap_or("");
    if kind != "checkout.session.completed" && kind != "checkout.session.async_payment_succeeded" {
        return Ok(Json(serde_json::json!({ "ignored": kind })));
    }
    let obj = &ev["data"]["object"];
    if obj["payment_status"].as_str() != Some("paid") {
        return Ok(Json(serde_json::json!({ "pending": true })));
    }
    let session = obj["id"].as_str().unwrap_or("").to_string();
    let amount = obj["amount_total"].as_i64().unwrap_or(0);
    let Some(invoice) = obj["metadata"]["invoice_id"].as_str().and_then(|v| v.parse::<Uuid>().ok()) else {
        return Ok(Json(serde_json::json!({ "ignored": "sans facture" })));
    };
    if session.is_empty() || amount <= 0 {
        return Err(ApiError::BadRequest("session incomplète".into()));
    }
    let recorded = record_card_payment(&s, studio, invoice, &session, amount).await?;
    Ok(Json(serde_json::json!({ "recorded": recorded })))
}

/// Enregistre le paiement (une seule fois par session), solde la facture si
/// tout est payé et prévient dans la discussion du client.
async fn record_card_payment(s: &AppState, studio: Uuid, invoice: Uuid, session: &str, amount: i64) -> ApiResult<bool> {
    let mut tx = s.db.begin().await?;
    let row: Option<(String, i64, Option<Uuid>, Uuid, Option<String>)> = sqlx::query_as(
        "SELECT status, total, project_id, client_id, number FROM invoices WHERE id = $1 AND studio_id = $2 FOR UPDATE",
    )
    .bind(invoice)
    .bind(studio)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status, total, project, client, number)) = row else { return Ok(false) };
    let (paid,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(amount), 0)::BIGINT FROM invoice_payments WHERE invoice_id = $1")
            .bind(invoice)
            .fetch_one(&mut *tx)
            .await?;
    let remaining = total - paid;
    if status != "sent" || remaining <= 0 {
        // Payée entre-temps (virement saisi à la main, double paiement) : à rembourser depuis Stripe.
        tracing::warn!(%invoice, session, amount, "paiement Stripe reçu pour une facture déjà soldée");
        return Ok(false);
    }
    let amount = amount.min(remaining);
    let inserted = sqlx::query(
        "INSERT INTO invoice_payments (id, invoice_id, amount, paid_on, note, external_id)
         VALUES ($1, $2, $3, $4, 'Carte bancaire (Stripe)', $5) ON CONFLICT DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(invoice)
    .bind(amount)
    .bind(Utc::now().date_naive())
    .bind(session)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Ok(false);
    }
    if amount == remaining {
        sqlx::query("UPDATE invoices SET status = 'paid', paid_at = now(), updated_at = now() WHERE id = $1")
            .bind(invoice)
            .execute(&mut *tx)
            .await?;
        if let Some(project) = project {
            crate::steps::complete_first_of_kind(&mut tx, project, studio_core::process::StepKind::Invoice).await?;
        }
    }
    let msg = format!(
        "💳 Paiement par carte reçu : {} pour la facture {}. Merci !",
        studio_core::finance::format_money(amount, "EUR"),
        number.unwrap_or_default()
    );
    crate::room::insert_message(&mut tx, studio, client, "member", "Paiement", &msg).await?;
    tx.commit().await?;
    Ok(true)
}
