//! Bibliothèque et documents : règles pures sur les fichiers (noms, types,
//! affichage en ligne) et sur les liens de documents.

/// Taille maximale d'un fichier envoyé (octets).
pub const MAX_FILE_BYTES: usize = 50 * 1024 * 1024;

/// Nettoie un nom de fichier fourni par le navigateur : pas de chemin, pas
/// de caractères de contrôle, longueur bornée, extension conservée.
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').trim();
    if cleaned.is_empty() {
        return "fichier".into();
    }
    if cleaned.chars().count() <= 120 {
        return cleaned.into();
    }
    // Trop long : on coupe le nom en gardant l'extension.
    let (stem, ext) = match cleaned.rfind('.') {
        Some(i) if cleaned.len() - i <= 10 => (&cleaned[..i], &cleaned[i..]),
        _ => (cleaned, ""),
    };
    let keep = 120 - ext.chars().count();
    format!("{}{}", stem.chars().take(keep).collect::<String>(), ext)
}

/// Type MIME d'après l'extension (le type annoncé par le navigateur n'est pas fiable).
pub fn mime_from_name(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "heic" => "image/heic",
        "pdf" => "application/pdf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "zip" => "application/zip",
        "ai" => "application/postscript",
        "eps" => "application/postscript",
        "psd" => "image/vnd.adobe.photoshop",
        "fig" => "application/octet-stream",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "txt" | "md" => "text/plain; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "key" => "application/x-iwork-keynote-sffkey",
        _ => "application/octet-stream",
    }
}

/// Types qu'on peut afficher dans la page sans risque. SVG et HTML peuvent
/// contenir du script : ils sont toujours servis en téléchargement.
pub fn inline_safe(mime: &str) -> bool {
    matches!(
        mime,
        "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/avif" | "application/pdf" | "video/mp4" | "video/webm" | "audio/mpeg"
    ) || mime.starts_with("text/plain")
}

/// Famille d'un fichier, pour l'icône et les filtres.
pub fn family(mime: &str) -> &'static str {
    if mime.starts_with("image/") {
        "image"
    } else if mime.starts_with("video/") {
        "video"
    } else if mime == "application/pdf" {
        "pdf"
    } else if mime.starts_with("font/") {
        "font"
    } else if mime == "application/zip" {
        "archive"
    } else {
        "file"
    }
}

/// Lien de document accepté : http(s) seulement. Les liens Figma sont
/// reconnus pour être intégrés via l'embed officiel.
pub fn check_link(url: &str) -> Result<LinkKind, &'static str> {
    let u = url.trim();
    if !(u.starts_with("https://") || u.starts_with("http://")) || u.len() > 2000 || u.contains(char::is_whitespace) {
        return Err("lien http(s) attendu");
    }
    let host = u.split("://").nth(1).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("");
    if host == "figma.com" || host.ends_with(".figma.com") {
        Ok(LinkKind::Figma)
    } else {
        Ok(LinkKind::Other)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum LinkKind {
    Figma,
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filenames_are_cleaned() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("C:\\Users\\x\\Logo final.ai"), "Logo final.ai");
        assert_eq!(sanitize_filename("  ..  "), "fichier");
        assert_eq!(sanitize_filename("a<b>c?.png"), "abc.png");
        let long = format!("{}.pdf", "x".repeat(300));
        let s = sanitize_filename(&long);
        assert_eq!(s.chars().count(), 120);
        assert!(s.ends_with(".pdf"));
    }

    #[test]
    fn mime_and_inline() {
        assert_eq!(mime_from_name("Photo.JPG"), "image/jpeg");
        assert_eq!(mime_from_name("noext"), "application/octet-stream");
        assert!(inline_safe("image/png"));
        assert!(inline_safe("application/pdf"));
        assert!(!inline_safe("image/svg+xml"), "un SVG peut porter du script");
        assert!(!inline_safe("text/html"));
        assert_eq!(family("font/woff2"), "font");
    }

    #[test]
    fn links() {
        assert_eq!(check_link("https://www.figma.com/design/abc/Logo"), Ok(LinkKind::Figma));
        assert_eq!(check_link("https://figma.com.evil.io/x"), Ok(LinkKind::Other));
        assert!(check_link("javascript:alert(1)").is_err());
        assert!(check_link("https://a b").is_err());
    }
}
