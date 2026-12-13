//! Contrats et factures : modèles, calcul des montants, modèle de contrat
//! par défaut. Les montants sont en centimes pour éviter les arrondis flottants.

use serde::{Deserialize, Serialize};
use thiserror::Error;

// ---------- Factures ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvoiceLine {
    pub description: String,
    /// Prix unitaire HT en centimes.
    pub unit_price: i64,
    /// Quantité en centièmes (150 = 1,5), pour facturer des demi-journées.
    pub quantity: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub subtotal: i64,
    pub vat: i64,
    pub total: i64,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum InvoiceError {
    #[error("la facture n'a aucune ligne")]
    NoLines,
    #[error("ligne {0} : description manquante")]
    EmptyDescription(usize),
    #[error("ligne {0} : quantité ou prix négatif")]
    Negative(usize),
    #[error("taux de TVA invalide")]
    BadVat,
    #[error("l'échéance précède la date d'émission")]
    DueBeforeIssue,
}

/// Arrondi au centime le plus proche (demi vers le haut), sur entiers.
fn div_round(n: i64, d: i64) -> i64 {
    if n >= 0 { (n + d / 2) / d } else { -((-n + d / 2) / d) }
}

/// Montant HT d'une ligne, arrondi au centime.
pub fn line_amount(l: &InvoiceLine) -> i64 {
    div_round(l.unit_price * l.quantity, 100)
}

/// Totaux d'une facture. `vat_rate` en points de base (2000 = 20 %).
pub fn totals(lines: &[InvoiceLine], vat_rate: i64) -> Totals {
    let subtotal: i64 = lines.iter().map(line_amount).sum();
    let vat = div_round(subtotal * vat_rate, 10_000);
    Totals { subtotal, vat, total: subtotal + vat }
}

pub fn validate_invoice(
    lines: &[InvoiceLine],
    vat_rate: i64,
    issue: chrono::NaiveDate,
    due: chrono::NaiveDate,
) -> Result<(), InvoiceError> {
    if lines.is_empty() {
        return Err(InvoiceError::NoLines);
    }
    for (i, l) in lines.iter().enumerate() {
        if l.description.trim().is_empty() {
            return Err(InvoiceError::EmptyDescription(i + 1));
        }
        if l.unit_price < 0 || l.quantity < 0 {
            return Err(InvoiceError::Negative(i + 1));
        }
    }
    if !(0..=10_000).contains(&vat_rate) {
        return Err(InvoiceError::BadVat);
    }
    if due < issue {
        return Err(InvoiceError::DueBeforeIssue);
    }
    Ok(())
}

/// Numéro affiché : `2026-0007`. La numérotation est continue par studio.
pub fn invoice_number(year: i32, seq: i64) -> String {
    format!("{year}-{seq:04}")
}

// ---------- Contrats ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractSection {
    pub title: String,
    pub body: String,
}

/// Remplace les variables `{client}`, `{studio}`, `{projet}`, `{montant}`.
pub fn fill(text: &str, vars: &[(&str, &str)]) -> String {
    let mut out = text.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Modèle de contrat de prestation de design, en 12 clauses.
/// Texte original, à faire relire par un juriste avant usage réel.
pub fn default_contract() -> Vec<ContractSection> {
    let s = |t: &str, b: &str| ContractSection { title: t.into(), body: b.into() };
    vec![
        s("Parties", "Le présent contrat est conclu entre {studio}, ci-après « le Studio », et {client}, ci-après « le Client »."),
        s("Objet de la mission", "Le Studio réalise pour le Client le projet « {projet} », dont le détail figure dans la proposition acceptée. Toute demande hors de ce périmètre fera l'objet d'un devis complémentaire."),
        s("Prix et règlement", "Le prix de la mission est de {montant} hors taxes. Un acompte de 50 % est dû à la signature, le solde à la livraison. Les factures sont payables sous 7 jours. Tout retard entraîne des pénalités au taux légal et une indemnité forfaitaire de 40 € pour frais de recouvrement."),
        s("Calendrier", "Le Studio s'engage sur le calendrier communiqué au lancement. Les délais sont suspendus tant que le Client n'a pas fourni les éléments ou validations attendus."),
        s("Révisions", "Chaque étape de création comprend deux séries de modifications. Les séries supplémentaires sont facturées au temps passé, après accord du Client."),
        s("Propriété intellectuelle", "Les droits d'exploitation des créations finales sont cédés au Client, pour le monde entier et pour la durée légale des droits, à compter du paiement intégral. Les pistes non retenues restent la propriété du Studio."),
        s("Confidentialité", "Chaque partie garde confidentielles les informations reçues de l'autre pendant la mission et deux ans après sa fin."),
        s("Résiliation", "Chaque partie peut mettre fin au contrat par écrit en cas de manquement de l'autre resté sans effet quinze jours après une mise en demeure. Le travail réalisé jusqu'à la résiliation reste dû."),
        s("Responsabilité", "La responsabilité du Studio est limitée au montant des honoraires perçus au titre du contrat. Le Client garantit détenir les droits sur les éléments qu'il fournit."),
        s("Modifications du contrat", "Toute modification fait l'objet d'un avenant signé par les deux parties. L'avenant ne modifie pas le texte d'origine, il s'y ajoute."),
        s("Droit applicable", "Le contrat est soumis au droit français. À défaut d'accord amiable, les tribunaux du ressort du siège du Studio sont compétents."),
        s("Signature électronique", "Les parties reconnaissent la valeur de la signature électronique apposée via la plateforme, qui conserve la date, l'heure et l'identité du signataire."),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn l(price: i64, qty: i64) -> InvoiceLine {
        InvoiceLine { description: "x".into(), unit_price: price, quantity: qty }
    }

    #[test]
    fn totals_round_to_the_cent() {
        // 3 × 333,33 € = 999,99 € ; TVA 20 % = 200,00 € (199,998 arrondi)
        let t = totals(&[l(33_333, 300)], 2000);
        assert_eq!(t, Totals { subtotal: 99_999, vat: 20_000, total: 119_999 });
        // demi-journée : 450 € × 0,5
        assert_eq!(line_amount(&l(45_000, 50)), 22_500);
        assert_eq!(totals(&[], 2000).total, 0);
    }

    #[test]
    fn validation() {
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        assert_eq!(validate_invoice(&[], 2000, d("2026-01-01"), d("2026-01-08")), Err(InvoiceError::NoLines));
        assert_eq!(validate_invoice(&[l(-1, 100)], 2000, d("2026-01-01"), d("2026-01-08")), Err(InvoiceError::Negative(1)));
        assert_eq!(validate_invoice(&[l(1, 100)], 2000, d("2026-01-08"), d("2026-01-01")), Err(InvoiceError::DueBeforeIssue));
        assert_eq!(validate_invoice(&[l(1, 100)], 2000, d("2026-01-01"), d("2026-01-08")), Ok(()));
    }

    #[test]
    fn contract_template_and_variables() {
        let c = default_contract();
        assert_eq!(c.len(), 12);
        let p = fill(&c[0].body, &[("studio", "Atelier Nord"), ("client", "Lumen")]);
        assert!(p.contains("Atelier Nord") && p.contains("Lumen") && !p.contains('{'));
        assert_eq!(invoice_number(2026, 7), "2026-0007");
    }
}
