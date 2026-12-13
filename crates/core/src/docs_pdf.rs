//! Factures et contrats au format PDF (mise en page A4 sobre, mentions
//! légales françaises).

use chrono::{DateTime, NaiveDate, Utc};

use crate::finance::format_money;
use crate::paperwork::{ContractSection, InvoiceLine, line_amount, totals};
use crate::pdf::{Align, Flow, INK, MUTED, RULE, Rgb, text_width, wrap};

pub struct Issuer {
    pub name: String,
    pub legal_name: Option<String>,
    pub address: Option<String>,
    pub siret: Option<String>,
    pub vat_number: Option<String>,
    pub iban: Option<String>,
    pub bic: Option<String>,
}

pub struct InvoicePdf<'a> {
    pub issuer: &'a Issuer,
    pub number: Option<&'a str>,
    pub issue_date: NaiveDate,
    pub due_date: NaiveDate,
    pub currency: &'a str,
    pub client_name: &'a str,
    pub client_address: Option<&'a str>,
    pub lines: &'a [InvoiceLine],
    pub vat_rate: i64,
    pub notes: &'a str,
    pub payment_link: Option<&'a str>,
    pub paid: i64,
    pub status: &'a str,
}

fn d(date: NaiveDate) -> String {
    date.format("%d/%m/%Y").to_string()
}

/// Heure de Paris : UTC+2 entre le dernier dimanche de mars et le dernier
/// dimanche d'octobre (bascule à 01:00 UTC), UTC+1 sinon.
pub fn paris_time(at: DateTime<Utc>) -> chrono::NaiveDateTime {
    use chrono::{Datelike, NaiveDate, TimeZone, Weekday};
    let last_sunday = |month: u32| {
        let mut d = NaiveDate::from_ymd_opt(at.year(), month, 31).expect("31 mars/octobre");
        while d.weekday() != Weekday::Sun {
            d = d.pred_opt().expect("date");
        }
        Utc.from_utc_datetime(&d.and_hms_opt(1, 0, 0).expect("heure"))
    };
    let summer = at >= last_sunday(3) && at < last_sunday(10);
    (at + chrono::Duration::hours(if summer { 2 } else { 1 })).naive_utc()
}

fn dt(at: DateTime<Utc>) -> String {
    paris_time(at).format("%d/%m/%Y à %H:%M").to_string()
}

fn qty(q: i64) -> String {
    if q % 100 == 0 { (q / 100).to_string() } else { format!("{},{:02}", q / 100, q % 100).trim_end_matches('0').to_string() }
}

/// Bloc d'adresse multiligne à partir d'un texte (retours à la ligne ou virgules).
fn address_lines(a: &str) -> Vec<String> {
    a.split(['\n']).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

pub fn invoice_pdf(inv: &InvoicePdf) -> Vec<u8> {
    let iss = inv.issuer;
    let title = match inv.number {
        Some(n) => format!("Facture {n}"),
        None => "Facture (brouillon)".into(),
    };
    let mut f = Flow::new(&title, iss.legal_name.as_deref().unwrap_or(&iss.name));
    let (l, r) = (f.left, f.right);

    // En-tête : émetteur à gauche, titre et dates à droite.
    let mut y = f.y;
    f.pdf.text(l, y + 4.0, 12.0, true, INK, Align::Left, iss.legal_name.as_deref().unwrap_or(&iss.name));
    f.pdf.text(r, y + 8.0, 20.0, true, INK, Align::Right, &title);
    let mut ly = y + 20.0;
    for line in iss.address.as_deref().map(address_lines).unwrap_or_default() {
        f.pdf.text(l, ly, 9.0, false, MUTED, Align::Left, &line);
        ly += 12.0;
    }
    if let Some(s) = &iss.siret { f.pdf.text(l, ly, 9.0, false, MUTED, Align::Left, &format!("SIRET {s}")); ly += 12.0; }
    if let Some(v) = &iss.vat_number { f.pdf.text(l, ly, 9.0, false, MUTED, Align::Left, &format!("TVA {v}")); ly += 12.0; }
    f.pdf.text(r, y + 28.0, 9.0, false, MUTED, Align::Right, &format!("Émise le {}", d(inv.issue_date)));
    f.pdf.text(r, y + 40.0, 9.0, false, MUTED, Align::Right, &format!("Échéance le {}", d(inv.due_date)));
    y = ly.max(y + 52.0) + 24.0;

    // Destinataire.
    f.pdf.text(l, y, 7.5, true, MUTED, Align::Left, "FACTURÉ À");
    y += 14.0;
    f.pdf.text(l, y, 10.0, true, INK, Align::Left, inv.client_name);
    for line in inv.client_address.map(address_lines).unwrap_or_default() {
        y += 12.0;
        f.pdf.text(l, y, 9.0, false, MUTED, Align::Left, &line);
    }
    f.y = y + 28.0;

    // Tableau des lignes.
    let cols = [r - 250.0, r - 160.0, r]; // fins de colonnes Qté, PU, Montant
    let head_y = f.y;
    f.pdf.text(l, head_y, 8.0, false, MUTED, Align::Left, "Description");
    f.pdf.text(cols[0], head_y, 8.0, false, MUTED, Align::Right, "Qté");
    f.pdf.text(cols[1], head_y, 8.0, false, MUTED, Align::Right, "Prix unitaire HT");
    f.pdf.text(cols[2], head_y, 8.0, false, MUTED, Align::Right, "Montant HT");
    f.y += 7.0;
    f.pdf.line(l, f.y, r, f.y, 0.6, RULE);
    let desc_w = cols[0] - 40.0 - l;
    for line in inv.lines {
        let rows = wrap(&line.description, desc_w, 9.5, false);
        let h = rows.len() as f32 * 13.0 + 10.0;
        f.ensure(h);
        let top = f.y + 16.0;
        for (i, row) in rows.iter().enumerate() {
            f.pdf.text(l, top + i as f32 * 13.0, 9.5, false, INK, Align::Left, row);
        }
        f.pdf.text(cols[0], top, 9.5, false, INK, Align::Right, &qty(line.quantity));
        f.pdf.text(cols[1], top, 9.5, false, INK, Align::Right, &format_money(line.unit_price, inv.currency));
        f.pdf.text(cols[2], top, 9.5, false, INK, Align::Right, &format_money(line_amount(line), inv.currency));
        f.y += h;
        f.pdf.line(l, f.y, r, f.y, 0.4, RULE);
    }

    // Totaux.
    let t = totals(inv.lines, inv.vat_rate);
    f.ensure(90.0);
    let lx = r - 200.0;
    let mut ty = f.y + 20.0;
    let vat_label = if inv.vat_rate == 0 { "TVA".to_string() } else { format!("TVA {} %", pct(inv.vat_rate)) };
    for (label, value) in [("Total HT", t.subtotal), (vat_label.as_str(), t.vat)] {
        f.pdf.text(lx, ty, 9.5, false, MUTED, Align::Left, label);
        f.pdf.text(r, ty, 9.5, false, INK, Align::Right, &format_money(value, inv.currency));
        ty += 15.0;
    }
    f.pdf.line(lx, ty - 6.0, r, ty - 6.0, 0.6, INK);
    ty += 8.0;
    f.pdf.text(lx, ty, 11.0, true, INK, Align::Left, "Total TTC");
    f.pdf.text(r, ty, 11.0, true, INK, Align::Right, &format_money(t.total, inv.currency));
    if inv.paid > 0 {
        ty += 16.0;
        f.pdf.text(lx, ty, 9.5, false, MUTED, Align::Left, "Déjà réglé");
        f.pdf.text(r, ty, 9.5, false, INK, Align::Right, &format!("- {}", format_money(inv.paid, inv.currency)));
        ty += 15.0;
        f.pdf.text(lx, ty, 10.0, true, INK, Align::Left, "Reste à payer");
        f.pdf.text(r, ty, 10.0, true, INK, Align::Right, &format_money((t.total - inv.paid).max(0), inv.currency));
    }
    f.y = ty + 20.0;
    if inv.status == "paid" {
        stamp(&mut f, "PAYÉE", Rgb(0.0, 0.55, 0.25));
    }

    // Paiement et mentions.
    f.rule();
    if let Some(iban) = &iss.iban {
        let bic = iss.bic.as_deref().map(|b| format!(" · BIC {b}")).unwrap_or_default();
        f.para(&format!("Virement : IBAN {iban}{bic}"), 9.0, false, INK);
    }
    if let Some(link) = inv.payment_link {
        f.para(&format!("Paiement en ligne : {link}"), 9.0, false, INK);
    }
    if !inv.notes.trim().is_empty() {
        f.gap(4.0);
        f.para(inv.notes.trim(), 9.0, false, INK);
    }
    f.gap(6.0);
    if inv.vat_rate == 0 {
        f.para("TVA non applicable, art. 293 B du CGI.", 8.0, false, MUTED);
    }
    f.para(
        "En cas de retard de paiement, des pénalités au taux de trois fois le taux d'intérêt légal sont exigibles, ainsi qu'une indemnité forfaitaire de 40 € pour frais de recouvrement (art. L441-10 du Code de commerce). Pas d'escompte pour paiement anticipé.",
        8.0,
        false,
        MUTED,
    );
    f.finish()
}

fn pct(bp: i64) -> String {
    if bp % 100 == 0 { (bp / 100).to_string() } else { format!("{},{}", bp / 100, (bp % 100) / 10) }
}

fn stamp(f: &mut Flow, text: &str, color: Rgb) {
    let w = text_width(text, 11.0, true) + 20.0;
    let (x, y) = (f.left, f.y - 46.0);
    f.pdf.line(x, y, x + w, y, 1.2, color);
    f.pdf.line(x, y + 22.0, x + w, y + 22.0, 1.2, color);
    f.pdf.line(x, y, x, y + 22.0, 1.2, color);
    f.pdf.line(x + w, y, x + w, y + 22.0, 1.2, color);
    f.pdf.text(x + 10.0, y + 15.0, 11.0, true, color, Align::Left, text);
}

pub struct ContractPdf<'a> {
    pub issuer: &'a Issuer,
    pub title: &'a str,
    pub version: i32,
    pub effective_date: Option<NaiveDate>,
    pub client_name: &'a str,
    pub client_address: Option<&'a str>,
    pub sections: &'a [ContractSection],
    pub studio_signer: Option<&'a str>,
    pub studio_signed_at: Option<DateTime<Utc>>,
    pub client_signer: Option<&'a str>,
    pub client_signed_at: Option<DateTime<Utc>>,
    pub client_sign_ip: Option<&'a str>,
}

pub fn contract_pdf(c: &ContractPdf) -> Vec<u8> {
    let iss = c.issuer;
    let studio = iss.legal_name.as_deref().unwrap_or(&iss.name);
    let mut f = Flow::new(c.title, &format!("{} · {}", c.title, studio));
    let (l, r) = (f.left, f.right);
    f.pdf.text(l, f.y + 14.0, 20.0, true, INK, Align::Left, c.title);
    let meta = match c.effective_date {
        Some(d0) => format!("Version {} · prend effet le {}", c.version, d(d0)),
        None => format!("Version {}", c.version),
    };
    f.pdf.text(l, f.y + 32.0, 9.0, false, MUTED, Align::Left, &meta);
    f.y += 56.0;

    // Parties.
    let mid = l + (r - l) / 2.0 + 10.0;
    let top = f.y;
    f.pdf.text(l, top, 7.5, true, MUTED, Align::Left, "LE STUDIO");
    f.pdf.text(mid, top, 7.5, true, MUTED, Align::Left, "LE CLIENT");
    f.pdf.text(l, top + 14.0, 10.0, true, INK, Align::Left, studio);
    f.pdf.text(mid, top + 14.0, 10.0, true, INK, Align::Left, c.client_name);
    let mut a = top + 26.0;
    for line in iss.address.as_deref().map(address_lines).unwrap_or_default().into_iter().chain(iss.siret.as_ref().map(|s| format!("SIRET {s}"))) {
        f.pdf.text(l, a, 9.0, false, MUTED, Align::Left, &line);
        a += 12.0;
    }
    let mut b = top + 26.0;
    for line in c.client_address.map(address_lines).unwrap_or_default() {
        f.pdf.text(mid, b, 9.0, false, MUTED, Align::Left, &line);
        b += 12.0;
    }
    f.y = a.max(b) + 10.0;
    f.rule();

    for (i, s) in c.sections.iter().enumerate() {
        f.ensure(40.0);
        f.gap(8.0);
        f.para(&format!("{}. {}", i + 1, s.title), 11.0, true, INK);
        f.gap(2.0);
        f.para(&s.body, 9.5, false, INK);
    }

    // Signatures.
    f.ensure(110.0);
    f.gap(18.0);
    f.rule();
    let top = f.y + 8.0;
    let cols = [(l, "Pour le studio", c.studio_signer, c.studio_signed_at, None), (mid, "Pour le client", c.client_signer, c.client_signed_at, c.client_sign_ip)];
    for (x, label, signer, at, ip) in cols {
        f.pdf.text(x, top, 7.5, true, MUTED, Align::Left, &label.to_uppercase());
        f.pdf.text(x, top + 16.0, 11.0, true, INK, Align::Left, signer.unwrap_or("—"));
        let when = at.map(|t| format!("Signé électroniquement le {}", dt(t))).unwrap_or_else(|| "Non signé".into());
        f.pdf.text(x, top + 30.0, 8.5, false, MUTED, Align::Left, &when);
        if let (Some(ip), Some(_)) = (ip, at) {
            f.pdf.text(x, top + 42.0, 8.0, false, MUTED, Align::Left, &format!("Adresse IP : {ip}"));
        }
    }
    f.y = top + 56.0;
    f.finish()
}

#[cfg(test)]
mod tests {
    #[test]
    fn heure_de_paris() {
        use chrono::TimeZone;
        let hiver = chrono::Utc.with_ymd_and_hms(2026, 12, 13, 10, 16, 0).unwrap();
        let ete = chrono::Utc.with_ymd_and_hms(2026, 7, 1, 10, 0, 0).unwrap();
        let bascule = chrono::Utc.with_ymd_and_hms(2026, 3, 29, 1, 0, 0).unwrap();
        assert_eq!(super::paris_time(hiver).format("%H:%M").to_string(), "11:16");
        assert_eq!(super::paris_time(ete).format("%H:%M").to_string(), "12:00");
        assert_eq!(super::paris_time(bascule).format("%H:%M").to_string(), "03:00");
    }

    use super::*;

    fn issuer() -> Issuer {
        Issuer {
            name: "Studio".into(),
            legal_name: Some("Studio Démo SAS".into()),
            address: Some("12 rue des Arts\n69001 Lyon".into()),
            siret: Some("123 456 789 00012".into()),
            vat_number: None,
            iban: Some("FR76 3000".into()),
            bic: None,
        }
    }

    #[test]
    fn invoice_renders_totals_and_mentions() {
        let iss = issuer();
        let lines = vec![InvoiceLine { description: "Création du logo".into(), unit_price: 150000, quantity: 100 }];
        let bytes = invoice_pdf(&InvoicePdf {
            issuer: &iss, number: Some("2026-0004"), issue_date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            due_date: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(), currency: "EUR", client_name: "Camille",
            client_address: None, lines: &lines, vat_rate: 2000, notes: "", payment_link: None, paid: 50000, status: "sent",
        });
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.contains("(Facture 2026-0004)"));
        assert!(s.contains("1\\240800,00\\240\\200"), "total TTC 1 800,00 €");
        assert!(s.contains("Reste \\340 payer"));
        assert!(s.contains("40 \\200 pour frais de recouvrement"));
    }

    #[test]
    fn contract_lists_sections_and_signatures() {
        let iss = issuer();
        let sections: Vec<ContractSection> = (1..=30).map(|i| ContractSection { title: format!("Clause {i}"), body: "Texte de la clause. ".repeat(20) }).collect();
        let bytes = contract_pdf(&ContractPdf {
            issuer: &iss, title: "Contrat de prestation", version: 2, effective_date: None, client_name: "Camille", client_address: None,
            sections: &sections, studio_signer: Some("Jules"), studio_signed_at: Some(Utc::now()), client_signer: None, client_signed_at: None, client_sign_ip: None,
        });
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.contains("(30. Clause 30)"));
        assert!(s.contains("/Count 3") || s.contains("/Count 4") || s.contains("/Count 5"), "plusieurs pages");
        assert!(s.contains("Non sign\\351"));
    }
}
