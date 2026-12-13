//! Artefacts : mini-outils et prototypes HTML (fichier seul ou archive zip)
//! ou liens (Figma, site). Règles de chemins et choix de la page d'entrée.

/// Taille maximale d'une archive décompressée.
pub const MAX_BUNDLE_BYTES: u64 = 200 * 1024 * 1024;
pub const MAX_BUNDLE_FILES: usize = 2000;

/// Chemin relatif sûr (segments simples, pas de `..`, pas de chemin absolu,
/// pas de fichiers cachés hormis `.well-known`). `None` si à ignorer.
pub fn clean_path(raw: &str) -> Option<String> {
    let raw = raw.replace('\\', "/");
    let mut out = Vec::new();
    for seg in raw.split('/') {
        match seg {
            "" | "." => continue,
            ".." => return None,
            s if s.starts_with('.') && s != ".well-known" => return None,
            s if s.chars().any(|c| c.is_control() || c == ':') => return None,
            s => out.push(s),
        }
    }
    if out.is_empty() || out.first() == Some(&"__MACOSX") {
        return None;
    }
    Some(out.join("/"))
}

/// Préfixe commun quand toute l'archive est dans un seul dossier
/// (`projet/index.html`, `projet/app.js` → `projet/`).
pub fn common_prefix(paths: &[String]) -> String {
    let first = match paths.first().and_then(|p| p.split_once('/')) {
        Some((dir, _)) => dir,
        None => return String::new(),
    };
    if paths.iter().all(|p| p.starts_with(&format!("{first}/"))) {
        format!("{first}/")
    } else {
        String::new()
    }
}

/// Page d'entrée : `index.html` le moins profond, sinon le premier `.html`.
pub fn pick_entry(paths: &[String]) -> Option<String> {
    let depth = |p: &String| p.matches('/').count();
    let mut index: Vec<&String> = paths.iter().filter(|p| p.rsplit('/').next() == Some("index.html")).collect();
    index.sort_by_key(|p| depth(p));
    if let Some(p) = index.first() {
        return Some((*p).clone());
    }
    let mut html: Vec<&String> = paths.iter().filter(|p| p.ends_with(".html") || p.ends_with(".htm")).collect();
    html.sort_by_key(|p| (depth(p), p.len()));
    html.first().map(|p| (*p).clone())
}

/// Type MIME d'un fichier de prototype web.
pub fn web_mime(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "wasm" => "application/wasm",
        "xml" => "application/xml",
        "ico" => "image/x-icon",
        _ => crate::library::mime_from_name(path),
    }
}

/// Adresse à afficher dans un cadre pour un lien : intégration Figma
/// officielle pour un fichier Figma, sinon le lien tel quel.
pub fn embed_url(url: &str, figma: bool) -> String {
    if figma {
        let enc: String = url
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect();
        format!("https://www.figma.com/embed?embed_host=studio-os&url={enc}")
    } else {
        url.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chemins_et_entree() {
        assert_eq!(clean_path("site/index.html").as_deref(), Some("site/index.html"));
        assert_eq!(clean_path("./a//b.js").as_deref(), Some("a/b.js"));
        assert_eq!(clean_path("../etc/passwd"), None);
        assert_eq!(clean_path("a/../../b"), None);
        assert_eq!(clean_path("__MACOSX/._x"), None);
        assert_eq!(clean_path(".git/config"), None);
        assert_eq!(clean_path("C:\\x"), None);
        let p: Vec<String> = ["proto/index.html", "proto/app.js", "proto/img/a.png"].map(String::from).to_vec();
        assert_eq!(common_prefix(&p), "proto/");
        let stripped: Vec<String> = p.iter().map(|x| x["proto/".len()..].to_string()).collect();
        assert_eq!(pick_entry(&stripped).as_deref(), Some("index.html"));
        let q: Vec<String> = ["docs/guide.html", "pages/a/index.html", "b.htm"].map(String::from).to_vec();
        assert_eq!(common_prefix(&q), "");
        assert_eq!(pick_entry(&q).as_deref(), Some("pages/a/index.html"));
        assert_eq!(pick_entry(&["a.css".into()]), None);
        assert_eq!(web_mime("js/app.JS"), "text/javascript; charset=utf-8");
        assert_eq!(web_mime("a.png"), "image/png");
        assert!(embed_url("https://www.figma.com/design/abc/X", true).starts_with("https://www.figma.com/embed?embed_host=studio-os&url=https%3A%2F%2F"));
    }
}
