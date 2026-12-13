//! Agenda : export iCalendar (RFC 5545) pour s'abonner depuis Google Agenda,
//! Apple Calendrier ou Outlook.

use chrono::{DateTime, NaiveDate, Utc};

pub struct IcalEvent<'a> {
    pub uid: String,
    pub title: &'a str,
    pub description: &'a str,
    pub location: Option<&'a str>,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    /// Journée entière : seules les dates comptent.
    pub all_day: bool,
}

/// Échappe un texte selon la RFC 5545 (antislash, virgule, point-virgule, retours).
fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace('\n', "\\n")
}

/// Replie les lignes à 75 octets, comme l'exige le format.
fn fold(line: &str) -> String {
    let mut out = String::new();
    let mut count = 0;
    for ch in line.chars() {
        let n = ch.len_utf8();
        if count + n > 75 {
            out.push_str("\r\n ");
            count = 1;
        }
        out.push(ch);
        count += n;
    }
    out
}

fn date(d: NaiveDate) -> String {
    d.format("%Y%m%d").to_string()
}

fn stamp(t: DateTime<Utc>) -> String {
    t.format("%Y%m%dT%H%M%SZ").to_string()
}

pub fn ical(name: &str, events: &[IcalEvent], now: DateTime<Utc>) -> String {
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".into(),
        "PRODID:-//studio-os//agenda//FR".into(),
        "CALSCALE:GREGORIAN".into(),
        format!("X-WR-CALNAME:{}", escape(name)),
    ];
    for e in events {
        lines.push("BEGIN:VEVENT".into());
        lines.push(format!("UID:{}", e.uid));
        lines.push(format!("DTSTAMP:{}", stamp(now)));
        if e.all_day {
            let start = e.start.date_naive();
            // DTEND exclusif : le lendemain du dernier jour.
            let end = e.end.date_naive().max(start).succ_opt().unwrap_or(start);
            lines.push(format!("DTSTART;VALUE=DATE:{}", date(start)));
            lines.push(format!("DTEND;VALUE=DATE:{}", date(end)));
        } else {
            lines.push(format!("DTSTART:{}", stamp(e.start)));
            lines.push(format!("DTEND:{}", stamp(e.end)));
        }
        lines.push(format!("SUMMARY:{}", escape(e.title)));
        if !e.description.is_empty() {
            lines.push(format!("DESCRIPTION:{}", escape(e.description)));
        }
        if let Some(l) = e.location.filter(|l| !l.is_empty()) {
            lines.push(format!("LOCATION:{}", escape(l)));
        }
        lines.push("END:VEVENT".into());
    }
    lines.push("END:VCALENDAR".into());
    lines.iter().map(|l| fold(l)).collect::<Vec<_>>().join("\r\n") + "\r\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn renders_valid_calendar() {
        let start = Utc.with_ymd_and_hms(2027, 1, 14, 9, 0, 0).unwrap();
        let ev = IcalEvent {
            uid: "a@studio".into(),
            title: "Appel, Lumen; kick-off",
            description: "Ordre du jour\nmoodboard",
            location: Some("https://meet.example/abc"),
            start,
            end: start + chrono::Duration::hours(1),
            all_day: false,
        };
        let day = IcalEvent { uid: "b@studio".into(), title: "Livraison", description: "", location: None, start, end: start, all_day: true };
        let out = ical("Studio", &[ev, day], start);
        assert!(out.starts_with("BEGIN:VCALENDAR\r\n"));
        assert!(out.contains("SUMMARY:Appel\\, Lumen\\; kick-off"));
        assert!(out.contains("DESCRIPTION:Ordre du jour\\nmoodboard"));
        assert!(out.contains("DTSTART:20270114T090000Z"));
        assert!(out.contains("DTSTART;VALUE=DATE:20270114\r\nDTEND;VALUE=DATE:20270115"));
        assert!(out.ends_with("END:VCALENDAR\r\n"));
    }

    #[test]
    fn folds_long_lines() {
        let long = "é".repeat(100);
        let f = fold(&format!("SUMMARY:{long}"));
        assert!(f.split("\r\n").all(|l| l.len() <= 75));
    }
}
