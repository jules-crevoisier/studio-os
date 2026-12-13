//! Recherche d'images libres de droits (Openverse) pour remplir les moodboards.

use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct FoundImage {
    pub url: String,
    pub thumb: Option<String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub title: String,
    pub credit: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Deserialize)]
struct Page {
    results: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    url: String,
    thumbnail: Option<String>,
    width: Option<i32>,
    height: Option<i32>,
    title: Option<String>,
    creator: Option<String>,
    license: Option<String>,
    license_version: Option<String>,
    foreign_landing_url: Option<String>,
}

/// Cherche `n` photos pour une requête, page `page` (1 pour commencer).
/// Une erreur réseau donne une liste vide : un board reste utile sans images.
pub async fn search(http: &reqwest::Client, query: &str, n: usize, page: u32) -> Vec<FoundImage> {
    let url = format!(
        "https://api.openverse.org/v1/images/?q={}&page_size={}&page={}&license_type=commercial&category=photograph&mature=false",
        urlencode(query),
        n.clamp(1, 20),
        page.max(1)
    );
    let mut res = send(http, &url).await;
    // Une rafale refusée : on attend un peu et on retente une fois.
    if matches!(&res, Ok(r) if r.status() == reqwest::StatusCode::TOO_MANY_REQUESTS) {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        res = send(http, &url).await;
    }
    let res = match res {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            tracing::warn!(status = %r.status(), query, "recherche d'images refusée");
            return vec![];
        }
        Err(e) => {
            tracing::warn!(error = %e, query, "recherche d'images impossible");
            return vec![];
        }
    };
    let page: Page = match res.json().await {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!(error = %e, "réponse d'images illisible");
            return vec![];
        }
    };
    page.results
        .into_iter()
        .map(|h| FoundImage {
            credit: h.creator.map(|c| match &h.license {
                Some(l) => format!("{c} · {}", license_label(l, h.license_version.as_deref())),
                None => c,
            }),
            url: h.url,
            thumb: h.thumbnail,
            width: h.width,
            height: h.height,
            title: h.title.unwrap_or_default(),
            source_url: h.foreign_landing_url,
        })
        .collect()
}

/// « by-sa » + « 2.0 » donne « CC BY-SA 2.0 » ; « cc0 » donne « CC0 1.0 ».
fn license_label(l: &str, v: Option<&str>) -> String {
    let name = match l {
        "cc0" => "CC0".to_string(),
        "pdm" => "Domaine public".to_string(),
        other => format!("CC {}", other.to_uppercase()),
    };
    match v {
        Some(v) if l != "pdm" => format!("{name} {v}"),
        _ => name,
    }
}

async fn send(http: &reqwest::Client, url: &str) -> reqwest::Result<reqwest::Response> {
    let mut req = http.get(url);
    // Jeton Openverse facultatif (quotas plus larges qu'en anonyme).
    if let Ok(token) = std::env::var("OPENVERSE_TOKEN") {
        req = req.bearer_auth(token);
    }
    req.send().await
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn encodes_queries() {
        assert_eq!(super::urlencode("black & white"), "black+%26+white");
        assert_eq!(super::license_label("by-sa", Some("2.0")), "CC BY-SA 2.0");
        assert_eq!(super::license_label("cc0", Some("1.0")), "CC0 1.0");
    }
}
