//! Finance du studio : calendrier des relances de factures, ancienneté des
//! impayés et abonnements (dépenses récurrentes). Logique pure, sans I/O.

use chrono::{Datelike, Duration, Months, NaiveDate};
use serde::{Deserialize, Serialize};

/// Ton d'une relance : avant l'échéance, le jour même, ou en retard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderTone {
    Before,
    Due,
    After,
}

/// Une relance prévue : clé stable (pour ne l'envoyer qu'une fois), date, ton.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    pub key: String,
    pub date: NaiveDate,
    pub tone: ReminderTone,
}

/// Calendrier des relances d'une facture : 3 jours avant, le jour J,
/// 3 jours après, puis tous les 7 jours, jusqu'à `until` inclus.
pub fn reminder_schedule(due: NaiveDate, until: NaiveDate) -> Vec<Reminder> {
    let mut out = vec![
        Reminder { key: "before_3".into(), date: due - Duration::days(3), tone: ReminderTone::Before },
        Reminder { key: "due".into(), date: due, tone: ReminderTone::Due },
    ];
    let mut n = 3;
    loop {
        let date = due + Duration::days(n);
        if date > until && n > 3 {
            break;
        }
        out.push(Reminder { key: format!("after_{n}"), date, tone: ReminderTone::After });
        n += 7;
        if n > 3 + 7 * 52 {
            break; // garde-fou : un an de relances au plus
        }
    }
    out.retain(|r| r.date <= until);
    out
}

/// La relance à envoyer aujourd'hui, s'il y en a une : la plus récente échue
/// et pas encore envoyée. Les plus anciennes ne sont pas rattrapées, pour ne
/// jamais envoyer plusieurs e-mails d'un coup (facture publiée en retard,
/// serveur arrêté quelques jours...). Une relance « avant échéance » n'est
/// plus pertinente une fois l'échéance passée.
pub fn reminder_due_today(due: NaiveDate, today: NaiveDate, sent: &[String]) -> Option<Reminder> {
    let latest = reminder_schedule(due, today).pop()?;
    if sent.iter().any(|k| *k == latest.key) {
        return None;
    }
    if latest.tone == ReminderTone::Before && today >= due {
        return None;
    }
    Some(latest)
}

/// Textes de relance modifiables par le studio. Variables : {client},
/// {numero}, {montant}, {echeance}, {lien}, {studio}.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReminderTexts {
    pub before: String,
    pub due: String,
    pub after: String,
}

impl Default for ReminderTexts {
    fn default() -> Self {
        Self {
            before: "Bonjour {client},\n\nPetit rappel : la facture {numero} de {montant} arrive à échéance le {echeance}.\nVous pouvez la consulter et la régler ici : {lien}\n\nMerci !\n{studio}".into(),
            due: "Bonjour {client},\n\nLa facture {numero} de {montant} arrive à échéance aujourd'hui.\nLe détail et le paiement sont ici : {lien}\n\nBonne journée,\n{studio}".into(),
            after: "Bonjour {client},\n\nSauf erreur de notre part, la facture {numero} de {montant}, échue le {echeance}, reste à régler.\nVous la retrouverez ici : {lien}\nSi le paiement est déjà parti, ignorez ce message.\n\nMerci,\n{studio}".into(),
        }
    }
}

impl ReminderTexts {
    pub fn for_tone(&self, tone: ReminderTone) -> &str {
        match tone {
            ReminderTone::Before => &self.before,
            ReminderTone::Due => &self.due,
            ReminderTone::After => &self.after,
        }
    }
}

/// Remplace les variables `{nom}` connues ; les autres accolades restent telles quelles.
pub fn render(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Objet de l'e-mail de relance.
pub fn reminder_subject(tone: ReminderTone, number: &str) -> String {
    match tone {
        ReminderTone::Before => format!("Rappel : facture {number} bientôt à échéance"),
        ReminderTone::Due => format!("Facture {number} : échéance aujourd'hui"),
        ReminderTone::After => format!("Facture {number} en attente de règlement"),
    }
}

/// Montant en centimes au format français : « 1 234,50 € ».
pub fn format_money(cents: i64, currency: &str) -> String {
    let neg = cents < 0;
    let c = cents.unsigned_abs();
    let units = (c / 100).to_string();
    let mut grouped = String::new();
    for (i, ch) in units.chars().enumerate() {
        if i > 0 && (units.len() - i) % 3 == 0 {
            grouped.push('\u{202f}');
        }
        grouped.push(ch);
    }
    let sym = match currency {
        "EUR" => "€",
        "USD" => "$",
        "GBP" => "£",
        "CHF" => "CHF",
        other => other,
    };
    format!("{}{},{:02}\u{a0}{}", if neg { "-" } else { "" }, grouped, c % 100, sym)
}

/// Tranche d'ancienneté d'une facture ouverte.
pub fn aging_bucket(due: NaiveDate, today: NaiveDate) -> &'static str {
    let late = (today - due).num_days();
    match late {
        i64::MIN..=0 => "a_venir",
        1..=30 => "1_30",
        31..=60 => "31_60",
        61..=90 => "61_90",
        _ => "90_plus",
    }
}

/// Périodicité d'un abonnement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cycle {
    Monthly,
    Quarterly,
    Yearly,
}

impl Cycle {
    pub fn months(self) -> u32 {
        match self {
            Cycle::Monthly => 1,
            Cycle::Quarterly => 3,
            Cycle::Yearly => 12,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "monthly" => Some(Cycle::Monthly),
            "quarterly" => Some(Cycle::Quarterly),
            "yearly" => Some(Cycle::Yearly),
            _ => None,
        }
    }
}

/// Coût mensuel lissé, en centimes (arrondi au plus proche).
pub fn monthly_cost(amount: i64, cycle: Cycle) -> i64 {
    let m = cycle.months() as i64;
    (amount + m / 2) / m
}

/// Prochaine échéance à partir d'une date d'ancrage : la première ≥ `today`.
/// Les fins de mois sont conservées (31 janv. → 28 févr. → 31 mars).
pub fn next_payment(anchor: NaiveDate, cycle: Cycle, today: NaiveDate) -> NaiveDate {
    let mut k = 0u32;
    loop {
        let d = anchor
            .checked_add_months(Months::new(cycle.months() * k))
            .unwrap_or(anchor);
        if d >= today || k > 1200 {
            return d;
        }
        k += 1;
    }
}

/// Échéances d'un abonnement comprises dans un mois donné (0, 1 ou plus).
pub fn payments_in_month(anchor: NaiveDate, cycle: Cycle, year: i32, month: u32) -> Vec<NaiveDate> {
    let Some(start) = NaiveDate::from_ymd_opt(year, month, 1) else { return vec![] };
    let end = start.checked_add_months(Months::new(1)).unwrap_or(start);
    let mut out = vec![];
    let mut d = next_payment(anchor, cycle, start);
    while d < end {
        if d.year() == year && d.month() == month {
            out.push(d);
        }
        let k = (d.year() - anchor.year()) * 12 + d.month() as i32 - anchor.month() as i32;
        let next = anchor.checked_add_months(Months::new(k as u32 + cycle.months()));
        match next {
            Some(n) if n > d => d = n,
            _ => break,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn schedule_follows_the_rhythm() {
        let s = reminder_schedule(d("2026-12-20"), d("2027-01-10"));
        let keys: Vec<_> = s.iter().map(|r| (r.key.as_str(), r.date.to_string())).collect();
        assert_eq!(
            keys,
            vec![
                ("before_3", "2026-12-17".into()),
                ("due", "2026-12-20".into()),
                ("after_3", "2026-12-23".into()),
                ("after_10", "2026-12-30".into()),
                ("after_17", "2027-01-06".into()),
            ]
        );
    }

    #[test]
    fn only_the_latest_reminder_is_sent() {
        let due = d("2026-12-20");
        assert_eq!(reminder_due_today(due, d("2026-12-16"), &[]), None);
        assert_eq!(reminder_due_today(due, d("2026-12-17"), &[]).unwrap().key, "before_3");
        assert_eq!(reminder_due_today(due, d("2026-12-18"), &["before_3".into()]), None);
        // Publiée en retard : pas de rattrapage, seule la plus récente part.
        assert_eq!(reminder_due_today(due, d("2026-12-31"), &[]).unwrap().key, "after_10");
        assert_eq!(reminder_due_today(due, d("2026-12-31"), &["after_10".into()]), None);
        // Facture émise la veille de l'échéance : pas de « bientôt » le jour J.
        assert_eq!(reminder_due_today(due, d("2026-12-20"), &[]).unwrap().tone, ReminderTone::Due);
    }

    #[test]
    fn texts_render_variables() {
        let t = ReminderTexts::default();
        let out = render(&t.after, &[("client", "Camille"), ("numero", "2026-004"), ("montant", "1 200,00 €")]);
        assert!(out.starts_with("Bonjour Camille,"));
        assert!(out.contains("2026-004 de 1 200,00 €"));
        assert!(out.contains("{lien}"), "les variables absentes restent visibles");
    }

    #[test]
    fn money_is_french() {
        assert_eq!(format_money(123450, "EUR"), "1\u{202f}234,50\u{a0}€");
        assert_eq!(format_money(5, "EUR"), "0,05\u{a0}€");
        assert_eq!(format_money(100000000, "USD"), "1\u{202f}000\u{202f}000,00\u{a0}$");
    }

    #[test]
    fn aging() {
        let today = d("2026-12-13");
        assert_eq!(aging_bucket(d("2026-12-13"), today), "a_venir");
        assert_eq!(aging_bucket(d("2026-12-12"), today), "1_30");
        assert_eq!(aging_bucket(d("2026-10-01"), today), "61_90");
        assert_eq!(aging_bucket(d("2026-01-01"), today), "90_plus");
    }

    #[test]
    fn subscriptions_roll_forward() {
        assert_eq!(next_payment(d("2026-01-31"), Cycle::Monthly, d("2026-02-10")), d("2026-02-28"));
        assert_eq!(next_payment(d("2026-01-31"), Cycle::Monthly, d("2026-03-01")), d("2026-03-31"));
        assert_eq!(next_payment(d("2025-06-15"), Cycle::Yearly, d("2026-12-13")), d("2027-06-15"));
        assert_eq!(monthly_cost(12000, Cycle::Yearly), 1000);
        assert_eq!(monthly_cost(1000, Cycle::Quarterly), 333);
        assert_eq!(payments_in_month(d("2026-01-31"), Cycle::Monthly, 2026, 2), vec![d("2026-02-28")]);
        assert_eq!(payments_in_month(d("2026-03-10"), Cycle::Quarterly, 2026, 5), vec![]);
        assert_eq!(payments_in_month(d("2026-03-10"), Cycle::Quarterly, 2026, 6), vec![d("2026-06-10")]);
    }
}
