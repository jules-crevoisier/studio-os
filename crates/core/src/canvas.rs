//! Canvas : surface libre (post-it, textes, cadres, images, liens, artefacts,
//! flèches). Le document est stocké en JSON ; ce module le valide.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

pub const MAX_ITEMS: usize = 1500;
pub const MAX_TEXT: usize = 5000;
/// Bornes de la surface (en unités du canvas).
pub const LIMIT: f64 = 100_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Note,
    Text,
    Frame,
    Image,
    Link,
    Artifact,
    Arrow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: ItemKind,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub w: f64,
    #[serde(default)]
    pub h: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Image : adresse http(s) ou fichier de la bibliothèque (`/api/files/…`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
    /// Lien : page affichée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<String>,
    /// Flèche : éléments reliés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Doc {
    #[serde(default)]
    pub items: Vec<Item>,
}

fn color_ok(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
}

fn src_ok(s: &str) -> bool {
    let files = s.strip_prefix("/api/files/").and_then(|r| r.strip_suffix("/raw"));
    if let Some(id) = files {
        return id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    }
    (s.starts_with("https://") || s.starts_with("http://")) && s.len() <= 2000 && !s.contains(char::is_whitespace)
}

impl Doc {
    pub fn validate(&self) -> Result<(), String> {
        if self.items.len() > MAX_ITEMS {
            return Err(format!("au plus {MAX_ITEMS} éléments"));
        }
        let mut ids = HashSet::new();
        for it in &self.items {
            if it.id.is_empty() || it.id.len() > 40 || !ids.insert(it.id.as_str()) {
                return Err("identifiants d'éléments invalides".into());
            }
            for v in [it.x, it.y, it.w, it.h] {
                if !v.is_finite() || v.abs() > LIMIT {
                    return Err("position hors de la surface".into());
                }
            }
            if it.w < 0.0 || it.h < 0.0 {
                return Err("taille négative".into());
            }
            if it.text.as_ref().is_some_and(|t| t.chars().count() > MAX_TEXT) {
                return Err(format!("texte trop long ({MAX_TEXT} caractères au plus)"));
            }
            if it.color.as_deref().is_some_and(|c| !color_ok(c)) {
                return Err("couleur invalide".into());
            }
            match it.kind {
                ItemKind::Image => {
                    if !it.src.as_deref().is_some_and(src_ok) {
                        return Err("image sans adresse valide".into());
                    }
                }
                ItemKind::Link => {
                    let u = it.url.as_deref().unwrap_or("");
                    crate::library::check_link(u).map_err(|e| e.to_string())?;
                }
                ItemKind::Artifact => {
                    if it.artifact_id.as_ref().is_none_or(|a| a.len() != 36) {
                        return Err("artefact manquant".into());
                    }
                }
                _ => {}
            }
        }
        for it in self.items.iter().filter(|i| i.kind == ItemKind::Arrow) {
            for end in [&it.from, &it.to] {
                if let Some(e) = end {
                    if !ids.contains(e.as_str()) || e == &it.id {
                        return Err("flèche reliée à un élément absent".into());
                    }
                }
            }
        }
        Ok(())
    }

    /// Retire les flèches dont une extrémité a disparu (après suppression).
    pub fn prune_arrows(&mut self) {
        let ids: HashSet<String> = self.items.iter().filter(|i| i.kind != ItemKind::Arrow).map(|i| i.id.clone()).collect();
        self.items.retain(|i| {
            i.kind != ItemKind::Arrow || [&i.from, &i.to].iter().all(|e| e.as_ref().is_none_or(|x| ids.contains(x)))
        });
    }

    /// Fichiers de la bibliothèque utilisés par des images.
    pub fn file_ids(&self) -> Vec<String> {
        self.items
            .iter()
            .filter_map(|i| i.src.as_deref())
            .filter_map(|s| s.strip_prefix("/api/files/").and_then(|r| r.strip_suffix("/raw")))
            .map(String::from)
            .collect()
    }
}

/// Place des images en grille sous le contenu existant (import d'un board).
pub fn grid_below(doc: &Doc, sizes: &[(f64, f64)], cols: usize) -> Vec<(f64, f64, f64, f64)> {
    let bottom = doc.items.iter().map(|i| i.y + i.h).fold(0.0_f64, f64::max);
    let left = doc.items.iter().map(|i| i.x).fold(f64::INFINITY, f64::min);
    let left = if left.is_finite() { left } else { 0.0 };
    let cell = 260.0;
    let gap = 24.0;
    sizes
        .iter()
        .enumerate()
        .map(|(n, (w, h))| {
            let (w, h) = if *w > 0.0 && *h > 0.0 { (*w, *h) } else { (4.0, 3.0) };
            let scale = cell / w.max(h);
            let (c, r) = (n % cols, n / cols);
            (left + c as f64 * (cell + gap), bottom + 80.0 + r as f64 * (cell + gap), w * scale, h * scale)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, kind: ItemKind) -> Item {
        Item { id: id.into(), kind, x: 0.0, y: 0.0, w: 100.0, h: 80.0, text: None, color: None, src: None, url: None, artifact_id: None, from: None, to: None }
    }

    #[test]
    fn validation() {
        let mut d = Doc { items: vec![item("a", ItemKind::Note), item("b", ItemKind::Text)] };
        let mut arrow = item("c", ItemKind::Arrow);
        arrow.from = Some("a".into());
        arrow.to = Some("b".into());
        d.items.push(arrow);
        assert_eq!(d.validate(), Ok(()));

        let mut bad = d.clone();
        bad.items[0].x = f64::NAN;
        assert!(bad.validate().is_err());
        let mut bad = d.clone();
        bad.items.push(item("a", ItemKind::Note));
        assert!(bad.validate().is_err());
        let mut img = item("i", ItemKind::Image);
        img.src = Some("javascript:alert(1)".into());
        let mut bad = d.clone();
        bad.items.push(img.clone());
        assert!(bad.validate().is_err());
        img.src = Some("/api/files/0b01d912-421b-4c85-b158-cc6a4b7e3b3f/raw".into());
        let mut ok = d.clone();
        ok.items.push(img);
        assert_eq!(ok.validate(), Ok(()));
        assert_eq!(ok.file_ids(), vec!["0b01d912-421b-4c85-b158-cc6a4b7e3b3f".to_string()]);

        let mut bad = d.clone();
        bad.items[0].color = Some("red".into());
        assert!(bad.validate().is_err());

        let mut cut = d.clone();
        cut.items.retain(|i| i.id != "b");
        assert!(cut.validate().is_err());
        cut.prune_arrows();
        assert_eq!(cut.validate(), Ok(()));
        assert_eq!(cut.items.len(), 1);
    }

    #[test]
    fn grille() {
        let d = Doc { items: vec![Item { y: 100.0, h: 50.0, ..item("a", ItemKind::Note) }] };
        let g = grid_below(&d, &[(800.0, 600.0), (600.0, 900.0), (0.0, 0.0)], 2);
        assert_eq!(g[0], (0.0, 230.0, 260.0, 195.0));
        assert_eq!(g[1].0, 284.0);
        assert!((g[1].3 - 260.0).abs() < 1e-9);
        assert_eq!(g[2].1, 230.0 + 284.0);
    }
}
