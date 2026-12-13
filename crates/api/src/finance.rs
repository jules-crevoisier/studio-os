//! Finance : encaissements, vue d'ensemble, relances de factures et
//! abonnements du studio.

use std::collections::BTreeMap;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post, put},
};
use chrono::{Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use studio_core::finance::{self, Cycle, ReminderTexts, ReminderTone};
use uuid::Uuid;

use crate::{
    AppState,
    auth::MemberSession,
    error::{ApiError, ApiResult},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/studios/{studio}/finance", get(overview))
        .route("/api/studios/{studio}/finance/reminders", get(get_reminders).put(put_reminders))
        .route("/api/studios/{studio}/invoices/{id}/payments", get(list_payments).post(add_payment))
        .route("/api/studios/{studio}/invoices/{id}/payments/{pid}", axum::routing::delete(delete_payment))
        .route("/api/studios/{studio}/invoices/{id}/remind", post(remind_now))
        .route("/api/studios/{studio}/subscriptions", get(list_subscriptions).post(create_subscription))
        .route("/api/studios/{studio}/subscriptions/{id}", put(update_subscription).delete(delete_subscription))
}

fn today() -> NaiveDate {
    Utc::now().date_naive()
}

// ---------------------------------------------------------------- vue d'ensemble

#[derive(Deserialize)]
struct YearQuery {
    year: Option<i32>,
}

#[derive(Serialize)]
struct Month {
    month: u32,
    received: i64,
    last_year: i64,
}

#[derive(Serialize, sqlx::FromRow)]
struct OpenInvoice {
    id: Uuid,
    client_id: Uuid,
    number: Option<String>,
    issue_date: NaiveDate,
    due_date: NaiveDate,
    currency: String,
    total: i64,
    paid: i64,
    last_reminder: Option<chrono::DateTime<Utc>>,
    reminders: i64,
}

#[derive(Serialize)]
struct OpenOut {
    #[serde(flatten)]
    inv: OpenInvoice,
    remaining: i64,
    /// overdue | partial | sent
    state: &'static str,
    bucket: &'static str,
}

#[derive(Serialize)]
struct ClientTotals {
    client_id: Uuid,
    paid: i64,
    open: i64,
    overdue: i64,
}

#[derive(Serialize)]
struct Overview {
    year: i32,
    currency: String,
    received: i64,
    /// Encaissé l'an dernier sur la même période (au même jour de l'année).
    received_last_year_to_date: i64,
    received_last_year: i64,
    open_total: i64,
    overdue_total: i64,
    months: Vec<Month>,
    open: Vec<OpenOut>,
    aging: BTreeMap<&'static str, i64>,
    clients: Vec<ClientTotals>,
    reminders_enabled: bool,
}

async fn overview(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Query(q): Query<YearQuery>,
) -> ApiResult<Json<Overview>> {
    auth.check_studio(studio)?;
    let today = today();
    let year = q.year.unwrap_or(today.year());
    if !(2000..=2100).contains(&year) {
        return Err(ApiError::BadRequest("année invalide".into()));
    }

    // Encaissements des deux années, par jour.
    let pays: Vec<(NaiveDate, i64, Uuid)> = sqlx::query_as(
        "SELECT p.paid_on, p.amount, i.client_id FROM invoice_payments p
         JOIN invoices i ON i.id = p.invoice_id
         WHERE i.studio_id = $1 AND p.paid_on >= make_date($2 - 1, 1, 1) AND p.paid_on < make_date($2 + 1, 1, 1)",
    )
    .bind(studio)
    .bind(year)
    .fetch_all(&s.db)
    .await?;

    let mut months: Vec<Month> = (1..=12).map(|m| Month { month: m, received: 0, last_year: 0 }).collect();
    let (mut received, mut last_ytd, mut last_full) = (0, 0, 0);
    // Même jour de l'année précédente (29 févr. → 28 févr.).
    let cutoff = if year == today.year() {
        NaiveDate::from_ymd_opt(year - 1, today.month(), today.day())
            .or_else(|| NaiveDate::from_ymd_opt(year - 1, today.month(), today.day() - 1))
    } else {
        NaiveDate::from_ymd_opt(year - 1, 12, 31)
    };
    let mut paid_by_client: BTreeMap<Uuid, i64> = BTreeMap::new();
    for (day, amount, client) in &pays {
        let m = &mut months[day.month0() as usize];
        if day.year() == year {
            m.received += amount;
            received += amount;
            *paid_by_client.entry(*client).or_default() += amount;
        } else {
            m.last_year += amount;
            last_full += amount;
            if cutoff.is_some_and(|c| *day <= c) {
                last_ytd += amount;
            }
        }
    }

    // Factures ouvertes : envoyées et pas soldées.
    let open: Vec<OpenInvoice> = sqlx::query_as(
        "SELECT i.id, i.client_id, i.number, i.issue_date, i.due_date, i.currency, i.total,
                COALESCE((SELECT SUM(amount) FROM invoice_payments WHERE invoice_id = i.id), 0)::BIGINT AS paid,
                (SELECT MAX(sent_at) FROM invoice_reminders WHERE invoice_id = i.id AND sent_to <> '') AS last_reminder,
                (SELECT COUNT(*) FROM invoice_reminders WHERE invoice_id = i.id AND sent_to <> '') AS reminders
         FROM invoices i WHERE i.studio_id = $1 AND i.status = 'sent'
         ORDER BY i.due_date",
    )
    .bind(studio)
    .fetch_all(&s.db)
    .await?;

    let mut aging: BTreeMap<&'static str, i64> =
        ["a_venir", "1_30", "31_60", "61_90", "90_plus"].into_iter().map(|k| (k, 0)).collect();
    let (mut open_total, mut overdue_total) = (0, 0);
    let mut by_client: BTreeMap<Uuid, (i64, i64)> = BTreeMap::new();
    let open: Vec<OpenOut> = open
        .into_iter()
        .map(|inv| {
            let remaining = (inv.total - inv.paid).max(0);
            let bucket = finance::aging_bucket(inv.due_date, today);
            let overdue = inv.due_date < today;
            let state = if overdue { "overdue" } else if inv.paid > 0 { "partial" } else { "sent" };
            *aging.get_mut(bucket).unwrap() += remaining;
            open_total += remaining;
            let e = by_client.entry(inv.client_id).or_default();
            e.0 += remaining;
            if overdue {
                overdue_total += remaining;
                e.1 += remaining;
            }
            OpenOut { inv, remaining, state, bucket }
        })
        .collect();

    let mut ids: Vec<Uuid> = paid_by_client.keys().chain(by_client.keys()).copied().collect();
    ids.sort();
    ids.dedup();
    let mut clients: Vec<ClientTotals> = ids
        .into_iter()
        .map(|id| {
            let (open, overdue) = by_client.get(&id).copied().unwrap_or_default();
            ClientTotals { client_id: id, paid: paid_by_client.get(&id).copied().unwrap_or(0), open, overdue }
        })
        .collect();
    clients.sort_by_key(|c| -(c.paid + c.open));

    let (enabled,): (bool,) = sqlx::query_as("SELECT reminders_enabled FROM studios WHERE id = $1")
        .bind(studio)
        .fetch_one(&s.db)
        .await?;

    Ok(Json(Overview {
        year,
        currency: "EUR".into(),
        received,
        received_last_year_to_date: last_ytd,
        received_last_year: last_full,
        open_total,
        overdue_total,
        months,
        open,
        aging,
        clients,
        reminders_enabled: enabled,
    }))
}

// ---------------------------------------------------------------- encaissements

#[derive(Serialize, sqlx::FromRow)]
struct Payment {
    id: Uuid,
    amount: i64,
    paid_on: NaiveDate,
    note: String,
}

#[derive(Serialize)]
struct PaymentsOut {
    total: i64,
    paid: i64,
    status: String,
    payments: Vec<Payment>,
}

async fn invoice_state(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<(String, i64)> {
    sqlx::query_as("SELECT status, total FROM invoices WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn payments_out(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<PaymentsOut> {
    let (status, total) = invoice_state(s, studio, id).await?;
    let payments: Vec<Payment> = sqlx::query_as(
        "SELECT id, amount, paid_on, note FROM invoice_payments WHERE invoice_id = $1 ORDER BY paid_on, created_at",
    )
    .bind(id)
    .fetch_all(&s.db)
    .await?;
    let paid = payments.iter().map(|p| p.amount).sum();
    Ok(PaymentsOut { total, paid, status, payments })
}

async fn list_payments(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PaymentsOut>> {
    auth.check_studio(studio)?;
    payments_out(&s, studio, id).await.map(Json)
}

#[derive(Deserialize)]
struct NewPayment {
    /// Centimes ; absent = le reste dû.
    amount: Option<i64>,
    paid_on: Option<NaiveDate>,
    #[serde(default)]
    note: String,
}

/// Enregistre un encaissement. Quand la facture est soldée, elle passe en
/// « payée » et termine l'étape facture du projet lié.
async fn add_payment(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(p): Json<NewPayment>,
) -> ApiResult<Json<PaymentsOut>> {
    auth.check_studio(studio)?;
    let mut tx = s.db.begin().await?;
    let row: Option<(String, i64, Option<Uuid>)> = sqlx::query_as(
        "SELECT status, total, project_id FROM invoices WHERE id = $1 AND studio_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(studio)
    .fetch_optional(&mut *tx)
    .await?;
    let (status, total, project) = row.ok_or(ApiError::NotFound)?;
    if status != "sent" {
        return Err(ApiError::Conflict("seule une facture envoyée et non soldée peut recevoir un paiement".into()));
    }
    let (paid,): (i64,) =
        sqlx::query_as("SELECT COALESCE(SUM(amount), 0)::BIGINT FROM invoice_payments WHERE invoice_id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    let remaining = total - paid;
    let amount = p.amount.unwrap_or(remaining);
    if amount <= 0 {
        return Err(ApiError::BadRequest("montant invalide".into()));
    }
    if amount > remaining {
        return Err(ApiError::BadRequest(format!(
            "le montant dépasse le reste dû ({})",
            finance::format_money(remaining, "EUR")
        )));
    }
    let paid_on = p.paid_on.unwrap_or_else(today);
    if paid_on > today() {
        return Err(ApiError::BadRequest("la date d'encaissement ne peut pas être dans le futur".into()));
    }
    sqlx::query("INSERT INTO invoice_payments (id, invoice_id, amount, paid_on, note) VALUES ($1, $2, $3, $4, $5)")
        .bind(Uuid::new_v4())
        .bind(id)
        .bind(amount)
        .bind(paid_on)
        .bind(p.note.trim())
        .execute(&mut *tx)
        .await?;
    if amount == remaining {
        sqlx::query("UPDATE invoices SET status = 'paid', paid_at = now(), updated_at = now() WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        if let Some(project) = project {
            crate::steps::complete_first_of_kind(&mut tx, project, studio_core::process::StepKind::Invoice).await?;
        }
    }
    tx.commit().await?;
    payments_out(&s, studio, id).await.map(Json)
}

/// Annule un encaissement saisi par erreur ; une facture soldée redevient ouverte.
async fn delete_payment(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id, pid)): Path<(Uuid, Uuid, Uuid)>,
) -> ApiResult<Json<PaymentsOut>> {
    auth.check_studio(studio)?;
    invoice_state(&s, studio, id).await?;
    let mut tx = s.db.begin().await?;
    let gone = sqlx::query("DELETE FROM invoice_payments WHERE id = $1 AND invoice_id = $2")
        .bind(pid)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if gone.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    sqlx::query("UPDATE invoices SET status = 'sent', paid_at = NULL, updated_at = now() WHERE id = $1 AND status = 'paid'")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    payments_out(&s, studio, id).await.map(Json)
}

// ---------------------------------------------------------------- relances

#[derive(Serialize, Deserialize)]
struct ReminderSettings {
    enabled: bool,
    texts: ReminderTexts,
}

async fn load_settings(s: &AppState, studio: Uuid) -> ApiResult<(ReminderSettings, String)> {
    let (enabled, texts, name): (bool, Option<sqlx::types::Json<ReminderTexts>>, String) =
        sqlx::query_as("SELECT reminders_enabled, reminder_texts, name FROM studios WHERE id = $1")
            .bind(studio)
            .fetch_one(&s.db)
            .await?;
    Ok((ReminderSettings { enabled, texts: texts.map(|t| t.0).unwrap_or_default() }, name))
}

async fn get_reminders(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
) -> ApiResult<Json<ReminderSettings>> {
    auth.check_studio(studio)?;
    Ok(Json(load_settings(&s, studio).await?.0))
}

async fn put_reminders(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(v): Json<ReminderSettings>,
) -> ApiResult<Json<ReminderSettings>> {
    auth.check_studio(studio)?;
    for t in [&v.texts.before, &v.texts.due, &v.texts.after] {
        if t.trim().is_empty() || t.len() > 4000 {
            return Err(ApiError::BadRequest("chaque texte doit faire entre 1 et 4000 caractères".into()));
        }
        if !t.contains("{lien}") {
            return Err(ApiError::BadRequest("chaque texte doit contenir {lien} pour que le client puisse payer".into()));
        }
    }
    sqlx::query("UPDATE studios SET reminders_enabled = $2, reminder_texts = $3 WHERE id = $1")
        .bind(studio)
        .bind(v.enabled)
        .bind(sqlx::types::Json(&v.texts))
        .execute(&s.db)
        .await?;
    Ok(Json(v))
}

#[derive(sqlx::FromRow)]
struct ToRemind {
    id: Uuid,
    studio_id: Uuid,
    number: Option<String>,
    due_date: NaiveDate,
    currency: String,
    total: i64,
    token: String,
    client_name: String,
    client_email: String,
    paid: i64,
}

const TO_REMIND: &str = "SELECT i.id, i.studio_id, i.number, i.due_date, i.currency, i.total, i.token,
        c.name AS client_name, c.email AS client_email,
        COALESCE((SELECT SUM(amount) FROM invoice_payments WHERE invoice_id = i.id), 0)::BIGINT AS paid
    FROM invoices i JOIN clients c ON c.id = i.client_id";

async fn send_reminder(s: &AppState, inv: &ToRemind, tone: ReminderTone, stage: &str) -> ApiResult<bool> {
    let (settings, studio_name) = load_settings(s, inv.studio_id).await?;
    let number = inv.number.clone().unwrap_or_default();
    let remaining = finance::format_money(inv.total - inv.paid, &inv.currency);
    let link = format!("{}/i/{}", s.public_url, inv.token);
    let due = inv.due_date.format("%d/%m/%Y").to_string();
    let body = finance::render(
        settings.texts.for_tone(tone),
        &[
            ("client", &inv.client_name),
            ("numero", &number),
            ("montant", &remaining),
            ("echeance", &due),
            ("lien", &link),
            ("studio", &studio_name),
        ],
    );
    // L'insertion d'abord : l'index unique garantit un seul envoi par étape,
    // même si deux passages se chevauchent.
    let inserted = sqlx::query(
        "INSERT INTO invoice_reminders (id, invoice_id, stage, sent_to) VALUES ($1, $2, $3, $4)
         ON CONFLICT (invoice_id, stage) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(inv.id)
    .bind(stage)
    .bind(&inv.client_email)
    .execute(&s.db)
    .await?;
    if inserted.rows_affected() == 0 {
        return Ok(false);
    }
    s.mailer
        .send(&inv.client_email, &finance::reminder_subject(tone, &number), &body)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(true)
}

#[derive(Serialize)]
struct Reminded {
    sent_to: String,
    sent_at: chrono::DateTime<Utc>,
}

/// Relance manuelle depuis la ligne d'une facture (« Relancer »).
async fn remind_now(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Reminded>> {
    auth.check_studio(studio)?;
    let inv: ToRemind = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{TO_REMIND} WHERE i.id = $1 AND i.studio_id = $2"
    )))
    .bind(id)
    .bind(studio)
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let (status,): (String,) = sqlx::query_as("SELECT status FROM invoices WHERE id = $1").bind(id).fetch_one(&s.db).await?;
    if status != "sent" {
        return Err(ApiError::Conflict("seule une facture envoyée et non soldée peut être relancée".into()));
    }
    // Pas plus d'une relance manuelle par heure, pour éviter les doubles clics.
    let (recent,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM invoice_reminders WHERE invoice_id = $1 AND sent_to <> '' AND sent_at > now() - interval '1 hour')",
    )
    .bind(id)
    .fetch_one(&s.db)
    .await?;
    if recent {
        return Err(ApiError::Conflict("une relance est déjà partie il y a moins d'une heure".into()));
    }
    let tone = if inv.due_date < today() {
        ReminderTone::After
    } else if inv.due_date == today() {
        ReminderTone::Due
    } else {
        ReminderTone::Before
    };
    let stage = format!("manual-{}", Utc::now().timestamp());
    send_reminder(&s, &inv, tone, &stage).await?;
    Ok(Json(Reminded { sent_to: inv.client_email, sent_at: Utc::now() }))
}

/// Passage de fond : envoie les relances automatiques échues des studios
/// qui les ont activées. Appelé par la tâche de fond toutes les minutes.
pub async fn reminders_tick(s: &AppState) -> ApiResult<()> {
    let invoices: Vec<ToRemind> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{TO_REMIND} JOIN studios st ON st.id = i.studio_id
         WHERE st.reminders_enabled AND i.status = 'sent' AND i.due_date - 3 <= CURRENT_DATE"
    )))
    .fetch_all(&s.db)
    .await?;
    let today = today();
    for inv in invoices {
        if inv.paid >= inv.total {
            continue;
        }
        let sent: Vec<(String,)> = sqlx::query_as("SELECT stage FROM invoice_reminders WHERE invoice_id = $1")
            .bind(inv.id)
            .fetch_all(&s.db)
            .await?;
        let sent: Vec<String> = sent.into_iter().map(|(k,)| k).collect();
        if let Some(r) = finance::reminder_due_today(inv.due_date, today, &sent) {
            // Une relance (souvent manuelle) est partie il y a moins de 48 h :
            // l'étape est considérée comme faite, sans second e-mail.
            let (recent,): (bool,) = sqlx::query_as(
                "SELECT EXISTS (SELECT 1 FROM invoice_reminders
                 WHERE invoice_id = $1 AND sent_to <> '' AND sent_at > now() - interval '48 hours')",
            )
            .bind(inv.id)
            .fetch_one(&s.db)
            .await?;
            if recent {
                sqlx::query(
                    "INSERT INTO invoice_reminders (id, invoice_id, stage, sent_to) VALUES ($1, $2, $3, '')
                     ON CONFLICT (invoice_id, stage) DO NOTHING",
                )
                .bind(Uuid::new_v4())
                .bind(inv.id)
                .bind(&r.key)
                .execute(&s.db)
                .await?;
                continue;
            }
            if send_reminder(s, &inv, r.tone, &r.key).await? {
                tracing::info!(invoice = %inv.id, stage = %r.key, "relance envoyée");
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- abonnements

#[derive(Serialize, sqlx::FromRow)]
struct SubscriptionRow {
    id: Uuid,
    name: String,
    amount: i64,
    currency: String,
    cycle: String,
    anchor_date: NaiveDate,
    category: String,
    url: Option<String>,
    active: bool,
}

#[derive(Serialize)]
struct Subscription {
    #[serde(flatten)]
    row: SubscriptionRow,
    next_payment: NaiveDate,
    monthly: i64,
}

impl From<SubscriptionRow> for Subscription {
    fn from(row: SubscriptionRow) -> Self {
        let cycle = Cycle::parse(&row.cycle).unwrap_or(Cycle::Monthly);
        let next_payment = finance::next_payment(row.anchor_date, cycle, today());
        let monthly = finance::monthly_cost(row.amount, cycle);
        Subscription { row, next_payment, monthly }
    }
}

#[derive(Serialize)]
struct Renewal {
    id: Uuid,
    date: NaiveDate,
}

#[derive(Serialize)]
struct SubscriptionsOut {
    subscriptions: Vec<Subscription>,
    monthly_total: i64,
    yearly_total: i64,
    by_category: BTreeMap<String, i64>,
    /// Prélèvements du mois demandé (défaut : mois en cours).
    renewals: Vec<Renewal>,
}

#[derive(Deserialize)]
struct MonthQuery {
    month: Option<String>,
}

const SUB_COLS: &str = "id, name, amount, currency, cycle, anchor_date, category, url, active";

async fn list_subscriptions(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Query(q): Query<MonthQuery>,
) -> ApiResult<Json<SubscriptionsOut>> {
    auth.check_studio(studio)?;
    let rows: Vec<SubscriptionRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {SUB_COLS} FROM subscriptions WHERE studio_id = $1 ORDER BY active DESC, name"
    )))
    .bind(studio)
    .fetch_all(&s.db)
    .await?;
    let (y, m) = match q.month.as_deref() {
        Some(v) => {
            let d = NaiveDate::parse_from_str(&format!("{v}-01"), "%Y-%m-%d")
                .map_err(|_| ApiError::BadRequest("mois attendu au format AAAA-MM".into()))?;
            (d.year(), d.month())
        }
        None => (today().year(), today().month()),
    };
    let mut renewals = vec![];
    let mut by_category: BTreeMap<String, i64> = BTreeMap::new();
    let mut monthly_total = 0;
    for r in rows.iter().filter(|r| r.active) {
        let cycle = Cycle::parse(&r.cycle).unwrap_or(Cycle::Monthly);
        let monthly = finance::monthly_cost(r.amount, cycle);
        monthly_total += monthly;
        *by_category.entry(r.category.clone()).or_default() += monthly;
        for date in finance::payments_in_month(r.anchor_date, cycle, y, m) {
            renewals.push(Renewal { id: r.id, date });
        }
    }
    renewals.sort_by_key(|r| r.date);
    Ok(Json(SubscriptionsOut {
        subscriptions: rows.into_iter().map(Subscription::from).collect(),
        monthly_total,
        yearly_total: monthly_total * 12,
        by_category,
        renewals,
    }))
}

#[derive(Deserialize)]
struct SubscriptionInput {
    name: String,
    amount: i64,
    #[serde(default = "eur")]
    currency: String,
    cycle: String,
    anchor_date: NaiveDate,
    #[serde(default)]
    category: String,
    url: Option<String>,
    #[serde(default = "yes")]
    active: bool,
}

fn eur() -> String {
    "EUR".into()
}
fn yes() -> bool {
    true
}

fn check_sub(v: &SubscriptionInput) -> ApiResult<()> {
    let name = v.name.trim();
    if name.is_empty() || name.len() > 120 {
        return Err(ApiError::BadRequest("nom requis (120 caractères au plus)".into()));
    }
    if v.amount < 0 || v.amount > 100_000_000 {
        return Err(ApiError::BadRequest("montant invalide".into()));
    }
    if Cycle::parse(&v.cycle).is_none() {
        return Err(ApiError::BadRequest("périodicité : monthly, quarterly ou yearly".into()));
    }
    if !matches!(v.currency.as_str(), "EUR" | "USD" | "GBP" | "CHF") {
        return Err(ApiError::BadRequest("devise non prise en charge".into()));
    }
    if v.category.len() > 60 {
        return Err(ApiError::BadRequest("catégorie trop longue".into()));
    }
    if let Some(u) = v.url.as_deref().filter(|u| !u.is_empty()) {
        if !(u.starts_with("https://") || u.starts_with("http://")) || u.len() > 500 {
            return Err(ApiError::BadRequest("adresse web invalide".into()));
        }
    }
    Ok(())
}

async fn load_sub(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<Subscription> {
    let row: SubscriptionRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {SUB_COLS} FROM subscriptions WHERE id = $1 AND studio_id = $2"
    )))
    .bind(id)
    .bind(studio)
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(row.into())
}

fn category(v: &SubscriptionInput) -> String {
    let c = v.category.trim();
    if c.is_empty() { "Logiciels".into() } else { c.into() }
}

async fn create_subscription(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(v): Json<SubscriptionInput>,
) -> ApiResult<Json<Subscription>> {
    auth.check_studio(studio)?;
    check_sub(&v)?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO subscriptions (id, studio_id, name, amount, currency, cycle, anchor_date, category, url, active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(studio)
    .bind(v.name.trim())
    .bind(v.amount)
    .bind(&v.currency)
    .bind(&v.cycle)
    .bind(v.anchor_date)
    .bind(category(&v))
    .bind(v.url.as_deref().filter(|u| !u.is_empty()))
    .bind(v.active)
    .execute(&s.db)
    .await?;
    load_sub(&s, studio, id).await.map(Json)
}

async fn update_subscription(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<SubscriptionInput>,
) -> ApiResult<Json<Subscription>> {
    auth.check_studio(studio)?;
    check_sub(&v)?;
    let done = sqlx::query(
        "UPDATE subscriptions SET name = $3, amount = $4, currency = $5, cycle = $6, anchor_date = $7,
             category = $8, url = $9, active = $10
         WHERE id = $1 AND studio_id = $2",
    )
    .bind(id)
    .bind(studio)
    .bind(v.name.trim())
    .bind(v.amount)
    .bind(&v.currency)
    .bind(&v.cycle)
    .bind(v.anchor_date)
    .bind(category(&v))
    .bind(v.url.as_deref().filter(|u| !u.is_empty()))
    .bind(v.active)
    .execute(&s.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    load_sub(&s, studio, id).await.map(Json)
}

async fn delete_subscription(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<serde_json::Value>> {
    auth.check_studio(studio)?;
    let done = sqlx::query("DELETE FROM subscriptions WHERE id = $1 AND studio_id = $2")
        .bind(id)
        .bind(studio)
        .execute(&s.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}
