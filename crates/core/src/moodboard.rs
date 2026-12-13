//! Moodboards automatiques : à partir du profil de marque issu du quiz, on
//! propose plusieurs directions visuelles (palette, typographies, pistes
//! d'images). L'API complète ensuite chaque direction avec des images libres
//! de droits trouvées à partir des pistes.

use serde::{Deserialize, Serialize};

use crate::forms::Profile;

/// Les cinq axes du quiz de découverte, dans l'ordre.
const AXES: [&str; 5] = ["moderne", "expressif", "premium", "ludique", "riche"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Swatch {
    pub hex: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontPair {
    /// Police de titrage (Google Fonts).
    pub display: String,
    /// Police de texte (Google Fonts).
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Direction {
    pub key: String,
    pub name: String,
    pub summary: String,
    pub palette: Vec<Swatch>,
    pub fonts: FontPair,
    /// Recherches d'images (en anglais, pour les banques d'images libres).
    pub queries: Vec<String>,
    /// Proximité avec le profil, de 0 à 100.
    pub fit: u8,
}

struct Archetype {
    key: &'static str,
    name: &'static str,
    summary: &'static str,
    /// Position sur les axes `AXES`, de -100 à 100.
    target: [i32; 5],
    palette: [(&'static str, &'static str); 5],
    fonts: (&'static str, &'static str),
    queries: [&'static str; 3],
}

const ARCHETYPES: &[Archetype] = &[
    Archetype {
        key: "epure",
        name: "Épure nordique",
        summary: "Beaucoup d'air, des matières claires, une typographie nette. Le calme comme signature.",
        target: [60, -60, 30, -20, -80],
        palette: [("#F4F1EC", "Lin"), ("#D9D4CB", "Pierre"), ("#8A8F87", "Lichen"), ("#2F3532", "Ardoise"), ("#111111", "Encre")],
        fonts: ("Inter Tight", "Inter"),
        queries: ["scandinavian minimal interior", "light concrete texture", "linen natural light"],
    },
    Archetype {
        key: "luxe",
        name: "Luxe éditorial",
        summary: "Contrastes francs, empattements fins, détails dorés. Une marque qui se lit comme un magazine.",
        target: [0, -20, 90, -60, 10],
        palette: [("#0E0E0E", "Noir"), ("#F3EEE6", "Ivoire"), ("#B89B6A", "Laiton"), ("#5B4B3A", "Noyer"), ("#E8DCC8", "Sable")],
        fonts: ("Cormorant Garamond", "Manrope"),
        queries: ["editorial fashion black and white", "marble texture", "gold luxury detail"],
    },
    Archetype {
        key: "tech",
        name: "Précision technique",
        summary: "Grilles rigoureuses, lumière froide, accents électriques. La clarté d'un bon outil.",
        target: [90, 0, 40, -30, -40],
        palette: [("#0B0D12", "Nuit"), ("#1F6FEB", "Signal"), ("#E6EDF3", "Givre"), ("#8B949E", "Acier"), ("#39D353", "Néon")],
        fonts: ("Space Grotesk", "IBM Plex Sans"),
        queries: ["abstract technology light", "glass architecture", "futuristic minimal"],
    },
    Archetype {
        key: "pop",
        name: "Pop vibrante",
        summary: "Couleurs saturées, formes rondes, typographie généreuse. Une marque qu'on a envie de toucher.",
        target: [50, 90, -40, 90, 30],
        palette: [("#FF4F37", "Tomate"), ("#FFD23F", "Soleil"), ("#3BCEAC", "Menthe"), ("#540D6E", "Prune"), ("#FFF8EC", "Crème")],
        fonts: ("Bricolage Grotesque", "DM Sans"),
        queries: ["colorful pop art", "bright candy colors", "playful 3d shapes"],
    },
    Archetype {
        key: "artisan",
        name: "Atelier chaleureux",
        summary: "Terres cuites, textures, imperfections assumées. Le geste de la main au centre.",
        target: [-50, 10, 10, 10, 50],
        palette: [("#F2E8DA", "Argile"), ("#C8553D", "Terracotta"), ("#8C6E4A", "Cuir"), ("#2E4A3F", "Sapin"), ("#E9B872", "Miel")],
        fonts: ("Fraunces", "Work Sans"),
        queries: ["handmade ceramics", "terracotta texture", "craft workshop"],
    },
    Archetype {
        key: "heritage",
        name: "Héritage",
        summary: "Bleu profond, ors patinés, serifs de caractère. La confiance de ce qui dure.",
        target: [-80, -30, 60, -50, 60],
        palette: [("#1B2A41", "Marine"), ("#F5F0E6", "Vélin"), ("#A3824B", "Or vieilli"), ("#6B2D2D", "Bordeaux"), ("#C9C0AE", "Parchemin")],
        fonts: ("Playfair Display", "Source Serif 4"),
        queries: ["vintage library", "classic architecture columns", "antique engraving"],
    },
    Archetype {
        key: "organique",
        name: "Organique doux",
        summary: "Verts tendres, lumière naturelle, courbes souples. Une marque qui fait du bien.",
        target: [20, -10, 0, 30, -20],
        palette: [("#EDE6DB", "Avoine"), ("#A8B5A2", "Sauge"), ("#D9A48F", "Pêche"), ("#5E6B5C", "Mousse"), ("#FBF8F3", "Coton")],
        fonts: ("Outfit", "Nunito Sans"),
        queries: ["botanical soft light", "pastel natural still life", "wellness spa"],
    },
    Archetype {
        key: "brut",
        name: "Brut et audacieux",
        summary: "Béton, typographies massives, un accent qui claque. Une marque qui prend position.",
        target: [70, 70, 0, -10, 0],
        palette: [("#111111", "Carbone"), ("#F2F2F2", "Craie"), ("#FF3B00", "Orange vif"), ("#7A7A7A", "Béton"), ("#D9FF00", "Acide")],
        fonts: ("Archivo Black", "Archivo"),
        queries: ["brutalist architecture", "bold typography poster", "urban street"],
    },
];

/// Traduction des mots-clés du quiz en pistes de recherche d'images.
fn keyword_query(k: &str) -> Option<&'static str> {
    Some(match k {
        "épuré" | "minimaliste" | "minimal" | "espace blanc" => "minimal white space",
        "artisanal" | "fait main" => "handmade craft",
        "texture" => "material texture closeup",
        "technologique" => "technology abstract",
        "chaleureux" => "warm cozy light",
        "raffiné" | "élégant" => "elegant refined detail",
        "authentique" => "authentic documentary",
        "nature" => "nature landscape",
        "éditorial" | "magazine" => "editorial photography",
        "créatif" => "creative studio",
        "coloré" | "couleurs vives" => "vibrant colors",
        "doux" | "pastel" => "soft pastel",
        "luxe" | "doré" | "métal" => "luxury gold",
        "contraste" | "monochrome" => "black and white contrast",
        "aventure" => "outdoor adventure",
        "ludique" | "pop" => "playful pop",
        "serif" => "classic typography",
        "géométrique" | "formes graphiques" => "geometric shapes",
        "manuscrit" => "handwriting calligraphy",
        "typographie bold" => "bold typography",
        "beige" | "terre" => "earth tones",
        "vert forêt" => "forest green",
        "bleu nuit" => "midnight blue",
        "bordeaux" => "burgundy",
        "organique" | "matières naturelles" => "natural materials",
        "vintage" | "rétro" => "vintage retro",
        _ => return None,
    })
}

fn position(profile: &Profile) -> [i32; 5] {
    let mut p = [0; 5];
    for (i, axis) in AXES.iter().enumerate() {
        if let Some(s) = profile.scores.iter().find(|s| s.key == *axis) {
            p[i] = s.value.clamp(-100, 100);
        }
    }
    p
}

fn distance(a: &[i32; 5], b: &[i32; 5]) -> f64 {
    a.iter().zip(b).map(|(x, y)| ((x - y) as f64).powi(2)).sum::<f64>().sqrt()
}

/// Les `n` directions les plus proches du profil, de la plus fidèle à la plus
/// audacieuse. Les mots-clés du quiz enrichissent les recherches d'images.
pub fn directions(profile: &Profile, n: usize) -> Vec<Direction> {
    let pos = position(profile);
    // Distance maximale possible sur 5 axes de -100 à 100.
    let max = (5.0f64 * 200.0 * 200.0).sqrt();
    let mut ranked: Vec<(&Archetype, f64)> = ARCHETYPES.iter().map(|a| (a, distance(&pos, &a.target))).collect();
    ranked.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.key.cmp(b.0.key)));

    let extra: Vec<&str> = {
        let mut v: Vec<&str> = Vec::new();
        for k in &profile.keywords {
            if let Some(q) = keyword_query(k) {
                if !v.contains(&q) {
                    v.push(q);
                }
            }
        }
        v
    };

    ranked
        .into_iter()
        .take(n)
        .enumerate()
        .map(|(i, (a, d))| {
            let mut queries: Vec<String> = a.queries.iter().map(|q| q.to_string()).collect();
            // Chaque direction reçoit une piste issue des réponses du client, à tour de rôle.
            if !extra.is_empty() {
                let q = extra[i % extra.len()].to_string();
                if !queries.contains(&q) {
                    queries.insert(0, q);
                }
            }
            Direction {
                key: a.key.into(),
                name: a.name.into(),
                summary: a.summary.into(),
                palette: a.palette.iter().map(|(h, n)| Swatch { hex: h.to_string(), name: n.to_string() }).collect(),
                fonts: FontPair { display: a.fonts.0.into(), body: a.fonts.1.into() },
                queries,
                fit: (100.0 * (1.0 - d / max)).round().clamp(0.0, 100.0) as u8,
            }
        })
        .collect()
}

/// Une direction par sa clé (pour régénérer ou compléter un board).
pub fn archetype(key: &str) -> Option<Direction> {
    ARCHETYPES.iter().find(|a| a.key == key).map(|a| Direction {
        key: a.key.into(),
        name: a.name.into(),
        summary: a.summary.into(),
        palette: a.palette.iter().map(|(h, n)| Swatch { hex: h.to_string(), name: n.to_string() }).collect(),
        fonts: FontPair { display: a.fonts.0.into(), body: a.fonts.1.into() },
        queries: a.queries.iter().map(|q| q.to_string()).collect(),
        fit: 0,
    })
}

/// Toutes les directions disponibles (pour les ajouter à la main).
pub fn catalogue() -> Vec<Direction> {
    ARCHETYPES.iter().filter_map(|a| archetype(a.key)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forms::DimensionScore;

    fn profile(values: [i32; 5], keywords: &[&str]) -> Profile {
        Profile {
            scores: AXES
                .iter()
                .zip(values)
                .map(|(k, v)| DimensionScore { key: k.to_string(), low: String::new(), high: String::new(), value: v })
                .collect(),
            keywords: keywords.iter().map(|k| k.to_string()).collect(),
        }
    }

    #[test]
    fn closest_direction_comes_first() {
        let d = directions(&profile([5, 85, -35, 95, 25], &[]), 3);
        assert_eq!(d.len(), 3);
        assert_eq!(d[0].key, "pop");
        assert!(d[0].fit > d[1].fit);
        let d = directions(&profile([-85, -30, 65, -55, 55], &[]), 2);
        assert_eq!(d[0].key, "heritage");
    }

    #[test]
    fn keywords_feed_image_queries() {
        let d = directions(&profile([60, -60, 30, -20, -80], &["épuré", "nature", "inconnu"]), 3);
        assert_eq!(d[0].key, "epure");
        assert_eq!(d[0].queries[0], "minimal white space");
        assert_eq!(d[1].queries[0], "nature landscape");
        assert_eq!(d[2].queries[0], "minimal white space");
    }

    #[test]
    fn every_archetype_is_well_formed() {
        let c = catalogue();
        assert_eq!(c.len(), ARCHETYPES.len());
        for d in c {
            assert_eq!(d.palette.len(), 5);
            assert!(d.palette.iter().all(|s| s.hex.len() == 7 && s.hex.starts_with('#')));
        }
    }
}
