//! Contrats (rédaction, signature studio puis client, réémission) et factures
//! (brouillon, publication avec numéro continu, paiement), plus les mentions
//! légales du studio.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use studio_core::paperwork::{self, ContractSection, InvoiceLine, Totals};
use uuid::Uuid;

use crate::{
    AppState,
    auth::MemberSession,
    error::{ApiError, ApiResult},
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/studios/{studio}/settings", get(get_settings).put(put_settings))
        .route("/api/studios/{studio}/clients/{client}/contracts", get(list_contracts).post(create_contract))
        .route("/api/studios/{studio}/contracts/{id}", get(get_contract).put(put_contract))
        .route("/api/studios/{studio}/contracts/{id}/publish", post(publish_contract))
        .route("/api/studios/{studio}/contracts/{id}/reissue", post(reissue_contract))
        .route("/api/public/contracts/{token}", get(public_contract))
        .route("/api/public/contracts/{token}/sign", post(sign_contract))
        .route("/api/studios/{studio}/invoices", get(list_all_invoices))
        .route("/api/studios/{studio}/clients/{client}/invoices", get(list_invoices).post(create_invoice))
        .route("/api/studios/{studio}/invoices/{id}", get(get_invoice).put(put_invoice))
        .route("/api/studios/{studio}/invoices/{id}/publish", post(publish_invoice))
        .route("/api/studios/{studio}/invoices/{id}/paid", post(mark_paid))
        .route("/api/public/invoices/{token}", get(public_invoice))
        .route("/api/public/invoices/{token}/pdf", get(public_invoice_pdf))
        .route("/api/studios/{studio}/invoices/{id}/pdf", get(invoice_pdf))
        .route("/api/studios/{studio}/contracts/{id}/pdf", get(contract_pdf))
        .route("/api/public/contracts/{token}/pdf", get(public_contract_pdf))
}

fn token() -> String {
    let b: [u8; 24] = rand::rng().random();
    hex::encode(b)
}

async fn client_in_studio(s: &AppState, studio: Uuid, client: Uuid) -> ApiResult<(String, Option<String>)> {
    sqlx::query_as("SELECT name, billing_address FROM clients WHERE id = $1 AND studio_id = $2")
        .bind(client)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)
}

// ---------- Mentions légales ----------

#[derive(Serialize, Deserialize, sqlx::FromRow)]
struct Settings {
    name: String,
    legal_name: Option<String>,
    address: Option<String>,
    siret: Option<String>,
    vat_number: Option<String>,
    iban: Option<String>,
    bic: Option<String>,
}

const SETTINGS_SQL: &str = "SELECT name, legal_name, address, siret, vat_number, iban, bic FROM studios WHERE id = $1";

async fn get_settings(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>) -> ApiResult<Json<Settings>> {
    auth.check_studio(studio)?;
    Ok(Json(sqlx::query_as(SETTINGS_SQL).bind(studio).fetch_one(&s.db).await?))
}

async fn put_settings(
    State(s): State<AppState>,
    auth: MemberSession,
    Path(studio): Path<Uuid>,
    Json(v): Json<Settings>,
) -> ApiResult<Json<Settings>> {
    auth.check_studio(studio)?;
    if v.name.trim().is_empty() {
        return Err(ApiError::BadRequest("nom du studio obligatoire".into()));
    }
    let clean = |o: &Option<String>| o.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
    sqlx::query(
        "UPDATE studios SET name = $2, legal_name = $3, address = $4, siret = $5, vat_number = $6, iban = $7, bic = $8 WHERE id = $1",
    )
    .bind(studio)
    .bind(v.name.trim())
    .bind(clean(&v.legal_name))
    .bind(clean(&v.address))
    .bind(clean(&v.siret))
    .bind(clean(&v.vat_number))
    .bind(clean(&v.iban))
    .bind(clean(&v.bic))
    .execute(&s.db)
    .await?;
    Ok(Json(sqlx::query_as(SETTINGS_SQL).bind(studio).fetch_one(&s.db).await?))
}

// ---------- Contrats ----------

#[derive(Serialize, sqlx::FromRow)]
struct Contract {
    id: Uuid,
    client_id: Uuid,
    project_id: Option<Uuid>,
    title: String,
    effective_date: Option<NaiveDate>,
    sections: sqlx::types::Json<Vec<ContractSection>>,
    status: String,
    version: i32,
    replaces_id: Option<Uuid>,
    token: String,
    studio_signer: Option<String>,
    studio_signed_at: Option<DateTime<Utc>>,
    client_signer: Option<String>,
    client_signed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

const CONTRACT_COLS: &str = "id, client_id, project_id, title, effective_date, sections, status, version, replaces_id, token,
    studio_signer, studio_signed_at, client_signer, client_signed_at, created_at, updated_at";

async fn load_contract(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<Contract> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {CONTRACT_COLS} FROM contracts WHERE id = $1 AND studio_id = $2")))
        .bind(id)
        .bind(studio)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn list_contracts(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, client)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<Contract>>> {
    auth.check_studio(studio)?;
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {CONTRACT_COLS} FROM contracts WHERE studio_id = $1 AND client_id = $2 ORDER BY created_at DESC"
    )))
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct NewContract {
    project_id: Option<Uuid>,
}

async fn create_contract(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, client)): Path<(Uuid, Uuid)>,
    Json(input): Json<NewContract>,
) -> ApiResult<Json<Contract>> {
    auth.check_studio(studio)?;
    let (client_name, _) = client_in_studio(&s, studio, client).await?;
    let (studio_name,): (String,) = sqlx::query_as("SELECT COALESCE(legal_name, name) FROM studios WHERE id = $1")
        .bind(studio)
        .fetch_one(&s.db)
        .await?;
    let project_name: Option<(String,)> = match input.project_id {
        Some(p) => sqlx::query_as("SELECT name FROM projects WHERE id = $1 AND studio_id = $2 AND client_id = $3")
            .bind(p)
            .bind(studio)
            .bind(client)
            .fetch_optional(&s.db)
            .await?,
        None => None,
    };
    let project = project_name.map(|p| p.0).unwrap_or_else(|| "[projet]".into());
    let vars = [("studio", studio_name.as_str()), ("client", client_name.as_str()), ("projet", project.as_str()), ("montant", "[montant] €")];
    let sections: Vec<ContractSection> = paperwork::default_contract()
        .into_iter()
        .map(|c| ContractSection { title: c.title, body: paperwork::fill(&c.body, &vars) })
        .collect();
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO contracts (id, studio_id, client_id, project_id, title, effective_date, sections, token)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(studio)
    .bind(client)
    .bind(input.project_id)
    .bind(format!("Contrat de prestation : {project}"))
    .bind(Utc::now().date_naive())
    .bind(sqlx::types::Json(&sections))
    .bind(token())
    .execute(&s.db)
    .await?;
    load_contract(&s, studio, id).await.map(Json)
}

async fn get_contract(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Contract>> {
    auth.check_studio(studio)?;
    load_contract(&s, studio, id).await.map(Json)
}

#[derive(Deserialize)]
struct ContractEdit {
    title: String,
    effective_date: Option<NaiveDate>,
    sections: Vec<ContractSection>,
}

async fn put_contract(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<ContractEdit>,
) -> ApiResult<Json<Contract>> {
    auth.check_studio(studio)?;
    if v.title.trim().is_empty() {
        return Err(ApiError::BadRequest("titre obligatoire".into()));
    }
    let r = sqlx::query(
        "UPDATE contracts SET title = $3, effective_date = $4, sections = $5, updated_at = now()
         WHERE id = $1 AND studio_id = $2 AND status = 'draft'",
    )
    .bind(id)
    .bind(studio)
    .bind(v.title.trim())
    .bind(v.effective_date)
    .bind(sqlx::types::Json(&v.sections))
    .execute(&s.db)
    .await?;
    if r.rows_affected() == 0 {
        load_contract(&s, studio, id).await?;
        return Err(ApiError::Conflict("un contrat envoyé ne se modifie plus : réémettez-le".into()));
    }
    load_contract(&s, studio, id).await.map(Json)
}

#[derive(Deserialize)]
struct Signer {
    name: String,
}

/// Le studio signe en envoyant : le contrat devient lisible et signable par le client.
async fn publish_contract(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<Signer>,
) -> ApiResult<Json<Contract>> {
    auth.check_studio(studio)?;
    if v.name.trim().len() < 2 {
        return Err(ApiError::BadRequest("nom du signataire obligatoire".into()));
    }
    let c = load_contract(&s, studio, id).await?;
    if c.sections.0.iter().any(|x| x.body.contains("[montant]") || x.body.contains("[projet]")) {
        return Err(ApiError::BadRequest("complétez les champs entre crochets avant d'envoyer".into()));
    }
    let r = sqlx::query(
        "UPDATE contracts SET status = 'sent', studio_signer = $3, studio_signed_at = now(), updated_at = now()
         WHERE id = $1 AND studio_id = $2 AND status = 'draft'",
    )
    .bind(id)
    .bind(studio)
    .bind(v.name.trim())
    .execute(&s.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(ApiError::Conflict("contrat déjà envoyé".into()));
    }
    load_contract(&s, studio, id).await.map(Json)
}

/// Annule un contrat envoyé (non signé) et crée une version suivante en brouillon.
async fn reissue_contract(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Contract>> {
    auth.check_studio(studio)?;
    let mut tx = s.db.begin().await?;
    let old: Option<(Uuid, Option<Uuid>, String, Option<NaiveDate>, serde_json::Value, i32)> = sqlx::query_as(
        "UPDATE contracts SET status = 'void', updated_at = now()
         WHERE id = $1 AND studio_id = $2 AND status = 'sent'
         RETURNING client_id, project_id, title, effective_date, sections, version",
    )
    .bind(id)
    .bind(studio)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((client, project, title, date, sections, version)) = old else {
        return Err(ApiError::Conflict("seul un contrat envoyé et non signé peut être réémis".into()));
    };
    let new_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO contracts (id, studio_id, client_id, project_id, title, effective_date, sections, version, replaces_id, token)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(new_id)
    .bind(studio)
    .bind(client)
    .bind(project)
    .bind(title)
    .bind(date)
    .bind(sections)
    .bind(version + 1)
    .bind(id)
    .bind(token())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    load_contract(&s, studio, new_id).await.map(Json)
}

#[derive(Serialize)]
struct PublicContract {
    studio_name: String,
    client_name: String,
    #[serde(flatten)]
    contract: Contract,
}

async fn load_public_contract(s: &AppState, token: &str) -> ApiResult<PublicContract> {
    if token.len() != 48 {
        return Err(ApiError::NotFound);
    }
    let (studio, studio_name, client_name): (Uuid, String, String) = sqlx::query_as(
        "SELECT st.id, COALESCE(st.legal_name, st.name), c.name FROM contracts k
         JOIN studios st ON st.id = k.studio_id JOIN clients c ON c.id = k.client_id
         WHERE k.token = $1 AND k.status <> 'draft'",
    )
    .bind(token)
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let contract: Contract = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {CONTRACT_COLS} FROM contracts WHERE token = $1 AND studio_id = $2"
    )))
    .bind(token)
    .bind(studio)
    .fetch_one(&s.db)
    .await?;
    Ok(PublicContract { studio_name, client_name, contract })
}

async fn public_contract(State(s): State<AppState>, Path(token): Path<String>) -> ApiResult<Json<PublicContract>> {
    load_public_contract(&s, &token).await.map(Json)
}

#[derive(Deserialize)]
struct ClientSignature {
    name: String,
    /// Case « J'ai lu et j'accepte » cochée.
    accept: bool,
}

async fn sign_contract(
    State(s): State<AppState>,
    headers: HeaderMap,
    Path(token): Path<String>,
    Json(v): Json<ClientSignature>,
) -> ApiResult<Json<PublicContract>> {
    if !v.accept || v.name.trim().len() < 2 {
        return Err(ApiError::BadRequest("saisissez votre nom et acceptez le contrat".into()));
    }
    let ip = headers
        .get("x-forwarded-for")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.split(',').next())
        .map(|h| h.trim().to_string());
    let mut tx = s.db.begin().await?;
    let signed: Option<(Option<Uuid>,)> = sqlx::query_as(
        "UPDATE contracts SET status = 'signed', client_signer = $2, client_signed_at = now(), client_sign_ip = $3, updated_at = now()
         WHERE token = $1 AND status = 'sent' RETURNING project_id",
    )
    .bind(&token)
    .bind(v.name.trim())
    .bind(ip)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((project,)) = signed else {
        load_public_contract(&s, &token).await?;
        return Err(ApiError::Conflict("ce contrat n'est plus à signer".into()));
    };
    // La signature fait avancer le process du projet lié.
    if let Some(project) = project {
        crate::steps::complete_first_of_kind(&mut tx, project, studio_core::process::StepKind::Contract).await?;
    }
    tx.commit().await?;
    load_public_contract(&s, &token).await.map(Json)
}

// ---------- Factures ----------

#[derive(Serialize, sqlx::FromRow)]
struct InvoiceRow {
    id: Uuid,
    client_id: Uuid,
    project_id: Option<Uuid>,
    number: Option<String>,
    issue_date: NaiveDate,
    due_date: NaiveDate,
    currency: String,
    lines: sqlx::types::Json<Vec<InvoiceLine>>,
    vat_rate: i32,
    notes: String,
    payment_link: Option<String>,
    status: String,
    token: String,
    sent_at: Option<DateTime<Utc>>,
    paid_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    /// Somme des encaissements (centimes).
    paid: i64,
}

#[derive(Serialize)]
struct Invoice {
    #[serde(flatten)]
    row: InvoiceRow,
    totals: Totals,
    /// Envoyée, non payée et échéance dépassée.
    overdue: bool,
}

impl From<InvoiceRow> for Invoice {
    fn from(row: InvoiceRow) -> Self {
        let totals = paperwork::totals(&row.lines.0, row.vat_rate as i64);
        let overdue = row.status == "sent" && row.due_date < Utc::now().date_naive();
        Invoice { row, totals, overdue }
    }
}

const INVOICE_COLS: &str = "id, client_id, project_id, number, issue_date, due_date, currency, lines, vat_rate, notes,
    payment_link, status, token, sent_at, paid_at, created_at,
    COALESCE((SELECT SUM(p.amount) FROM invoice_payments p WHERE p.invoice_id = invoices.id), 0)::BIGINT AS paid";

async fn load_invoice(s: &AppState, studio: Uuid, id: Uuid) -> ApiResult<Invoice> {
    let row: InvoiceRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {INVOICE_COLS} FROM invoices WHERE id = $1 AND studio_id = $2"
    )))
    .bind(id)
    .bind(studio)
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(row.into())
}

async fn list_all_invoices(State(s): State<AppState>, auth: MemberSession, Path(studio): Path<Uuid>) -> ApiResult<Json<Vec<Invoice>>> {
    auth.check_studio(studio)?;
    let rows: Vec<InvoiceRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {INVOICE_COLS} FROM invoices WHERE studio_id = $1 ORDER BY issue_date DESC, created_at DESC"
    )))
    .bind(studio)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows.into_iter().map(Invoice::from).collect()))
}

async fn list_invoices(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, client)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Vec<Invoice>>> {
    auth.check_studio(studio)?;
    let rows: Vec<InvoiceRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {INVOICE_COLS} FROM invoices WHERE studio_id = $1 AND client_id = $2 ORDER BY created_at DESC"
    )))
    .bind(studio)
    .bind(client)
    .fetch_all(&s.db)
    .await?;
    Ok(Json(rows.into_iter().map(Invoice::from).collect()))
}

#[derive(Deserialize)]
struct NewInvoice {
    project_id: Option<Uuid>,
}

async fn create_invoice(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, client)): Path<(Uuid, Uuid)>,
    Json(input): Json<NewInvoice>,
) -> ApiResult<Json<Invoice>> {
    auth.check_studio(studio)?;
    client_in_studio(&s, studio, client).await?;
    let today = Utc::now().date_naive();
    let id = Uuid::new_v4();
    let lines = vec![InvoiceLine { description: String::new(), unit_price: 0, quantity: 100 }];
    sqlx::query(
        "INSERT INTO invoices (id, studio_id, client_id, project_id, issue_date, due_date, lines, notes, token)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(studio)
    .bind(client)
    .bind(input.project_id)
    .bind(today)
    .bind(today + Duration::days(7))
    .bind(sqlx::types::Json(&lines))
    .bind("Paiement à 7 jours par virement. Pénalités de retard au taux légal et indemnité forfaitaire de 40 € pour frais de recouvrement.")
    .bind(token())
    .execute(&s.db)
    .await?;
    load_invoice(&s, studio, id).await.map(Json)
}

async fn get_invoice(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Invoice>> {
    auth.check_studio(studio)?;
    load_invoice(&s, studio, id).await.map(Json)
}

#[derive(Deserialize)]
struct InvoiceEdit {
    issue_date: NaiveDate,
    due_date: NaiveDate,
    lines: Vec<InvoiceLine>,
    vat_rate: i32,
    notes: String,
    payment_link: Option<String>,
}

async fn put_invoice(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
    Json(v): Json<InvoiceEdit>,
) -> ApiResult<Json<Invoice>> {
    auth.check_studio(studio)?;
    let total = paperwork::totals(&v.lines, v.vat_rate as i64).total;
    let r = sqlx::query(
        "UPDATE invoices SET issue_date = $3, due_date = $4, lines = $5, vat_rate = $6, notes = $7, payment_link = $8,
                total = $9, updated_at = now()
         WHERE id = $1 AND studio_id = $2 AND status = 'draft'",
    )
    .bind(id)
    .bind(studio)
    .bind(v.issue_date)
    .bind(v.due_date)
    .bind(sqlx::types::Json(&v.lines))
    .bind(v.vat_rate)
    .bind(&v.notes)
    .bind(v.payment_link.as_deref().map(str::trim).filter(|x| !x.is_empty()))
    .bind(total)
    .execute(&s.db)
    .await?;
    if r.rows_affected() == 0 {
        load_invoice(&s, studio, id).await?;
        return Err(ApiError::Conflict("une facture publiée ne se modifie plus".into()));
    }
    load_invoice(&s, studio, id).await.map(Json)
}

/// Publie la facture : vérifie son contenu et les mentions du studio, puis lui
/// attribue le numéro suivant de la séquence du studio, dans la même transaction.
async fn publish_invoice(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Invoice>> {
    auth.check_studio(studio)?;
    let inv = load_invoice(&s, studio, id).await?;
    if inv.row.status != "draft" {
        return Err(ApiError::Conflict("facture déjà publiée".into()));
    }
    paperwork::validate_invoice(&inv.row.lines.0, inv.row.vat_rate as i64, inv.row.issue_date, inv.row.due_date)
        .map_err(|e| ApiError::BadRequest(e.to_string()))?;
    let (legal, address, siret): (Option<String>, Option<String>, Option<String>) =
        sqlx::query_as("SELECT legal_name, address, siret FROM studios WHERE id = $1")
            .bind(studio)
            .fetch_one(&s.db)
            .await?;
    if legal.is_none() || address.is_none() || siret.is_none() {
        return Err(ApiError::BadRequest(
            "renseignez la raison sociale, l'adresse et le SIRET du studio avant de publier".into(),
        ));
    }

    let mut tx = s.db.begin().await?;
    let (seq,): (i64,) = sqlx::query_as("UPDATE studios SET invoice_seq = invoice_seq + 1 WHERE id = $1 RETURNING invoice_seq")
        .bind(studio)
        .fetch_one(&mut *tx)
        .await?;
    let number = paperwork::invoice_number(chrono::Datelike::year(&inv.row.issue_date), seq);
    sqlx::query(
        "UPDATE invoices SET number = $3, status = 'sent', sent_at = now(), total = $4, updated_at = now()
         WHERE id = $1 AND studio_id = $2 AND status = 'draft'",
    )
    .bind(id)
    .bind(studio)
    .bind(&number)
    .bind(inv.totals.total)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    load_invoice(&s, studio, id).await.map(Json)
}

async fn mark_paid(State(s): State<AppState>, auth: MemberSession, Path((studio, id)): Path<(Uuid, Uuid)>) -> ApiResult<Json<Invoice>> {
    auth.check_studio(studio)?;
    let mut tx = s.db.begin().await?;
    let paid: Option<(Option<Uuid>,)> = sqlx::query_as(
        "UPDATE invoices SET status = 'paid', paid_at = now(), updated_at = now()
         WHERE id = $1 AND studio_id = $2 AND status = 'sent' RETURNING project_id",
    )
    .bind(id)
    .bind(studio)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((project,)) = paid else {
        load_invoice(&s, studio, id).await?;
        return Err(ApiError::Conflict("seule une facture envoyée peut être marquée payée".into()));
    };
    // Le reste dû devient un encaissement daté d'aujourd'hui (suivi des recettes).
    sqlx::query(
        "INSERT INTO invoice_payments (id, invoice_id, amount, paid_on)
         SELECT $2, i.id, i.total - COALESCE((SELECT SUM(amount) FROM invoice_payments WHERE invoice_id = i.id), 0), CURRENT_DATE
         FROM invoices i WHERE i.id = $1
           AND i.total > COALESCE((SELECT SUM(amount) FROM invoice_payments WHERE invoice_id = i.id), 0)",
    )
    .bind(id)
    .bind(Uuid::new_v4())
    .execute(&mut *tx)
    .await?;
    // Le paiement termine l'étape « facture » ouverte du projet lié.
    if let Some(project) = project {
        crate::steps::complete_first_of_kind(&mut tx, project, studio_core::process::StepKind::Invoice).await?;
    }
    tx.commit().await?;
    load_invoice(&s, studio, id).await.map(Json)
}

#[derive(Serialize)]
struct PublicInvoice {
    #[serde(flatten)]
    invoice: Invoice,
    studio: Settings,
    client_name: String,
    client_address: Option<String>,
    /// Paiement par carte (Stripe) activé par le studio.
    card_payment: bool,
}

async fn public_invoice(State(s): State<AppState>, Path(token): Path<String>) -> ApiResult<Json<PublicInvoice>> {
    if token.len() != 48 {
        return Err(ApiError::NotFound);
    }
    let (studio, client): (Uuid, Uuid) =
        sqlx::query_as("SELECT studio_id, client_id FROM invoices WHERE token = $1 AND status <> 'draft'")
            .bind(&token)
            .fetch_optional(&s.db)
            .await?
            .ok_or(ApiError::NotFound)?;
    let row: InvoiceRow = sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {INVOICE_COLS} FROM invoices WHERE token = $1")))
        .bind(&token)
        .fetch_one(&s.db)
        .await?;
    let settings: Settings = sqlx::query_as(SETTINGS_SQL).bind(studio).fetch_one(&s.db).await?;
    let (client_name, client_address) = client_in_studio(&s, studio, client).await?;
    let card_payment = crate::stripe::card_enabled(&s, studio).await?;
    Ok(Json(PublicInvoice { invoice: row.into(), studio: settings, client_name, client_address, card_payment }))
}

// ---------- PDF générés côté serveur ----------

fn issuer(st: Settings) -> studio_core::docs_pdf::Issuer {
    studio_core::docs_pdf::Issuer {
        name: st.name,
        legal_name: st.legal_name,
        address: st.address,
        siret: st.siret,
        vat_number: st.vat_number,
        iban: st.iban,
        bic: st.bic,
    }
}

/// Nom de fichier sûr pour l'en-tête Content-Disposition (ASCII seulement).
fn pdf_filename(base: &str) -> String {
    let mut out = String::new();
    for ch in base.chars() {
        let c = match ch {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' => 'a',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => c,
            _ => '-',
        };
        if !(c == '-' && out.ends_with('-')) {
            out.push(c);
        }
    }
    let t = out.trim_matches('-');
    format!("{}.pdf", if t.is_empty() { "document" } else { t })
}

fn pdf_response(bytes: Vec<u8>, filename: &str) -> axum::response::Response {
    use axum::http::{HeaderValue, header};
    use axum::response::IntoResponse;
    let disposition = format!("attachment; filename=\"{}\"", pdf_filename(filename));
    let mut res = bytes.into_response();
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/pdf"));
    h.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&disposition).unwrap_or(HeaderValue::from_static("attachment")),
    );
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    res
}

async fn render_invoice(s: &AppState, studio: Uuid, row: InvoiceRow) -> ApiResult<axum::response::Response> {
    let settings: Settings = sqlx::query_as(SETTINGS_SQL).bind(studio).fetch_one(&s.db).await?;
    let (client_name, client_address) = client_in_studio(s, studio, row.client_id).await?;
    let iss = issuer(settings);
    let bytes = studio_core::docs_pdf::invoice_pdf(&studio_core::docs_pdf::InvoicePdf {
        issuer: &iss,
        number: row.number.as_deref(),
        issue_date: row.issue_date,
        due_date: row.due_date,
        currency: &row.currency,
        client_name: &client_name,
        client_address: client_address.as_deref(),
        lines: &row.lines.0,
        vat_rate: row.vat_rate as i64,
        notes: &row.notes,
        payment_link: row.payment_link.as_deref(),
        paid: row.paid,
        status: &row.status,
    });
    let name = match &row.number {
        Some(n) => format!("Facture-{n}-{client_name}"),
        None => format!("Facture-brouillon-{client_name}"),
    };
    Ok(pdf_response(bytes, &name))
}

async fn render_contract(s: &AppState, studio: Uuid, c: Contract) -> ApiResult<axum::response::Response> {
    let settings: Settings = sqlx::query_as(SETTINGS_SQL).bind(studio).fetch_one(&s.db).await?;
    let (client_name, client_address) = client_in_studio(s, studio, c.client_id).await?;
    let (ip,): (Option<String>,) = sqlx::query_as("SELECT client_sign_ip FROM contracts WHERE id = $1")
        .bind(c.id)
        .fetch_one(&s.db)
        .await?;
    let iss = issuer(settings);
    let bytes = studio_core::docs_pdf::contract_pdf(&studio_core::docs_pdf::ContractPdf {
        issuer: &iss,
        title: &c.title,
        version: c.version,
        effective_date: c.effective_date,
        client_name: &client_name,
        client_address: client_address.as_deref(),
        sections: &c.sections.0,
        studio_signer: c.studio_signer.as_deref(),
        studio_signed_at: c.studio_signed_at,
        client_signer: c.client_signer.as_deref(),
        client_signed_at: c.client_signed_at,
        client_sign_ip: ip.as_deref(),
    });
    Ok(pdf_response(bytes, &format!("{}-V{}-{}", c.title, c.version, client_name)))
}

async fn invoice_pdf(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<axum::response::Response> {
    auth.check_studio(studio)?;
    let row: InvoiceRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {INVOICE_COLS} FROM invoices WHERE id = $1 AND studio_id = $2"
    )))
    .bind(id)
    .bind(studio)
    .fetch_optional(&s.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    render_invoice(&s, studio, row).await
}

async fn public_invoice_pdf(State(s): State<AppState>, Path(token): Path<String>) -> ApiResult<axum::response::Response> {
    if token.len() != 48 {
        return Err(ApiError::NotFound);
    }
    let (studio,): (Uuid,) = sqlx::query_as("SELECT studio_id FROM invoices WHERE token = $1 AND status <> 'draft'")
        .bind(&token)
        .fetch_optional(&s.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let row: InvoiceRow = sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT {INVOICE_COLS} FROM invoices WHERE token = $1")))
        .bind(&token)
        .fetch_one(&s.db)
        .await?;
    render_invoice(&s, studio, row).await
}

async fn contract_pdf(
    State(s): State<AppState>,
    auth: MemberSession,
    Path((studio, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<axum::response::Response> {
    auth.check_studio(studio)?;
    let c = load_contract(&s, studio, id).await?;
    render_contract(&s, studio, c).await
}

async fn public_contract_pdf(State(s): State<AppState>, Path(token): Path<String>) -> ApiResult<axum::response::Response> {
    let pc = load_public_contract(&s, &token).await?;
    let (studio,): (Uuid,) = sqlx::query_as("SELECT studio_id FROM contracts WHERE id = $1")
        .bind(pc.contract.id)
        .fetch_one(&s.db)
        .await?;
    render_contract(&s, studio, pc.contract).await
}
