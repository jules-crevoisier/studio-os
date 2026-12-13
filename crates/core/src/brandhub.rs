//! Brand Hub : le livrable final, une mini-charte en ligne faite de pages et
//! de blocs. Le document se stocke tel quel (JSON) ; ce module définit sa
//! forme, le valide, et prépare un premier jet à partir de ce que le projet
//! sait déjà (profil du quiz, direction choisie sur le moodboard, images
//! aimées par le client).

use serde::{Deserialize, Serialize};

use crate::{forms::Profile, moodboard::Direction};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HubDoc {
    pub styles: Styles,
    pub pages: Vec<Page>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Styles {
    pub colors: Vec<Color>,
    pub fonts: Fonts,
    #[serde(default)]
    pub logos: Vec<Logo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub name: String,
    pub hex: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fonts {
    pub display: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Logo {
    pub name: String,
    pub url: String,
    /// Fond conseillé (hex).
    pub background: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: String,
    #[serde(flatten)]
    pub kind: BlockKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GalleryImage {
    pub url: String,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub credit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scale {
    pub low: String,
    pub high: String,
    /// De -100 à 100.
    pub value: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BlockKind {
    Heading { text: String },
    Text { text: String },
    Image { url: String, #[serde(default)] caption: String },
    Gallery { images: Vec<GalleryImage> },
    /// Nuancier : reprend les couleurs des styles.
    Palette,
    /// Spécimen : reprend les polices des styles.
    Type,
    /// Logos sur leurs fonds conseillés.
    Logos,
    Keywords { words: Vec<String> },
    Scales { items: Vec<Scale> },
    DoDont { dos: Vec<String>, donts: Vec<String> },
    Quote { text: String, #[serde(default)] author: String },
    /// Téléchargements : couleurs en CSS, fiche pour les IA, logos.
    Downloads,
    Divider,
}

const MAX_PAGES: usize = 30;
const MAX_BLOCKS: usize = 200;
const MAX_TEXT: usize = 20_000;

fn hex_ok(h: &str) -> bool {
    h.len() == 7 && h.starts_with('#') && h[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn url_ok(u: &str) -> bool {
    (u.starts_with("https://") || u.starts_with("http://")) && u.len() <= 2000 && !u.contains(char::is_whitespace)
}

/// Vérifie qu'un document est sain avant de l'enregistrer.
pub fn validate(doc: &HubDoc) -> Result<(), String> {
    if doc.pages.is_empty() || doc.pages.len() > MAX_PAGES {
        return Err(format!("entre 1 et {MAX_PAGES} pages"));
    }
    if doc.styles.colors.len() > 24 {
        return Err("24 couleurs au maximum".into());
    }
    for c in &doc.styles.colors {
        if !hex_ok(&c.hex) {
            return Err(format!("couleur invalide : {}", c.hex));
        }
    }
    for l in &doc.styles.logos {
        // Une adresse vide est tolérée le temps de la saisie.
        if (!l.url.is_empty() && !url_ok(&l.url)) || !hex_ok(&l.background) {
            return Err(format!("logo « {} » : adresse ou fond invalide", l.name));
        }
    }
    if doc.styles.fonts.display.len() > 80 || doc.styles.fonts.body.len() > 80 {
        return Err("nom de police trop long".into());
    }
    let mut ids = std::collections::HashSet::new();
    for p in &doc.pages {
        if p.title.trim().is_empty() || p.title.len() > 80 {
            return Err("chaque page a un titre (80 caractères au plus)".into());
        }
        if !ids.insert(p.id.as_str()) {
            return Err("deux pages portent le même identifiant".into());
        }
        if p.blocks.len() > MAX_BLOCKS {
            return Err(format!("{MAX_BLOCKS} blocs au plus par page"));
        }
        for b in &p.blocks {
            let long = |s: &str| s.len() > MAX_TEXT;
            match &b.kind {
                BlockKind::Heading { text } | BlockKind::Text { text } if long(text) => return Err("texte trop long".into()),
                BlockKind::Quote { text, author } if long(text) || long(author) => return Err("citation trop longue".into()),
                BlockKind::Image { url, .. } if !url.is_empty() && !url_ok(url) => return Err("adresse d'image invalide".into()),
                BlockKind::Gallery { images } if images.len() > 60 || images.iter().any(|i| !url_ok(&i.url)) => {
                    return Err("galerie : 60 images au plus, adresses complètes".into());
                }
                BlockKind::Keywords { words } if words.len() > 40 => return Err("40 mots-clés au plus".into()),
                BlockKind::DoDont { dos, donts } if dos.len() + donts.len() > 40 => return Err("40 règles au plus".into()),
                BlockKind::Scales { items } if items.iter().any(|s| !(-100..=100).contains(&s.value)) => {
                    return Err("curseur hors limites".into());
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Tout ce qu'on sait du projet au moment de créer le Brand Hub.
pub struct Seed<'a> {
    pub brand: &'a str,
    pub direction: Option<&'a Direction>,
    pub profile: Option<&'a Profile>,
    /// Images aimées sur le moodboard : (adresse, crédit).
    pub liked: Vec<(String, Option<String>)>,
}

fn block(n: &mut u32, kind: BlockKind) -> Block {
    *n += 1;
    Block { id: format!("b{n}"), kind }
}

/// Premier jet du Brand Hub, à retoucher par le studio.
pub fn draft(seed: &Seed) -> HubDoc {
    let mut n = 0;
    let colors = match seed.direction {
        Some(d) => d.palette.iter().map(|s| Color { name: s.name.clone(), hex: s.hex.clone() }).collect(),
        None => vec![
            Color { name: "Encre".into(), hex: "#111111".into() },
            Color { name: "Papier".into(), hex: "#F5F3EF".into() },
            Color { name: "Accent".into(), hex: "#2F6FEB".into() },
        ],
    };
    let fonts = match seed.direction {
        Some(d) => Fonts { display: d.fonts.display.clone(), body: d.fonts.body.clone() },
        None => Fonts { display: "Inter Tight".into(), body: "Inter".into() },
    };

    let mut strategy = vec![
        block(&mut n, BlockKind::Heading { text: format!("Bienvenue dans l'univers {}", seed.brand) }),
        block(
            &mut n,
            BlockKind::Text {
                text: "Ce guide rassemble tout ce qu'il faut pour faire vivre la marque : sa raison d'être, son logo, ses couleurs, ses typographies et ses images. Gardez-le sous la main, partagez-le avec vos partenaires.".into(),
            },
        ),
    ];
    if let Some(p) = seed.profile {
        if !p.keywords.is_empty() {
            strategy.push(block(&mut n, BlockKind::Heading { text: "En quelques mots".into() }));
            strategy.push(block(&mut n, BlockKind::Keywords { words: p.keywords.iter().take(12).cloned().collect() }));
        }
        if !p.scores.is_empty() {
            strategy.push(block(&mut n, BlockKind::Heading { text: "Personnalité".into() }));
            strategy.push(block(
                &mut n,
                BlockKind::Scales {
                    items: p.scores.iter().map(|s| Scale { low: s.low.clone(), high: s.high.clone(), value: s.value }).collect(),
                },
            ));
        }
    }
    if let Some(d) = seed.direction {
        strategy.push(block(&mut n, BlockKind::Quote { text: d.summary.clone(), author: format!("Direction « {} »", d.name) }));
    }

    let mut pages = vec![
        Page { id: "strategie".into(), title: "Stratégie".into(), blocks: strategy },
        Page {
            id: "logo".into(),
            title: "Logo".into(),
            blocks: vec![
                block(&mut n, BlockKind::Heading { text: "Le logo".into() }),
                block(&mut n, BlockKind::Text { text: "Ajoutez les versions du logo dans le panneau Styles : elles s'affichent ici sur leurs fonds conseillés.".into() }),
                block(&mut n, BlockKind::Logos),
                block(
                    &mut n,
                    BlockKind::DoDont {
                        dos: vec!["Laisser une marge égale à la hauteur du symbole".into(), "Utiliser les fichiers fournis".into()],
                        donts: vec!["Déformer ou incliner le logo".into(), "Changer ses couleurs".into(), "Le poser sur une image chargée".into()],
                    },
                ),
            ],
        },
        Page {
            id: "couleurs".into(),
            title: "Couleurs".into(),
            blocks: vec![
                block(&mut n, BlockKind::Heading { text: "Couleurs".into() }),
                block(&mut n, BlockKind::Text { text: "La palette de la marque. Cliquez sur une couleur pour copier son code.".into() }),
                block(&mut n, BlockKind::Palette),
            ],
        },
        Page {
            id: "typographie".into(),
            title: "Typographie".into(),
            blocks: vec![
                block(&mut n, BlockKind::Heading { text: "Typographie".into() }),
                block(&mut n, BlockKind::Type),
                block(&mut n, BlockKind::Text { text: "Les deux polices sont gratuites sur Google Fonts : utilisez la première pour les titres, la seconde pour les textes.".into() }),
            ],
        },
    ];
    if !seed.liked.is_empty() {
        pages.push(Page {
            id: "photographie".into(),
            title: "Photographie".into(),
            blocks: vec![
                block(&mut n, BlockKind::Heading { text: "Univers photo".into() }),
                block(&mut n, BlockKind::Text { text: "Les images retenues pendant le moodboard donnent le ton : lumière, matières, cadrages.".into() }),
                block(
                    &mut n,
                    BlockKind::Gallery {
                        images: seed
                            .liked
                            .iter()
                            .take(24)
                            .map(|(url, credit)| GalleryImage { url: url.clone(), caption: String::new(), credit: credit.clone() })
                            .collect(),
                    },
                ),
            ],
        });
    }
    pages.push(Page {
        id: "fichiers".into(),
        title: "Fichiers".into(),
        blocks: vec![
            block(&mut n, BlockKind::Heading { text: "Fichiers".into() }),
            block(&mut n, BlockKind::Downloads),
        ],
    });
    HubDoc { styles: Styles { colors, fonts, logos: vec![] }, pages }
}

/// Fiche texte de la marque, pensée pour être donnée à une IA (ou à un
/// prestataire) : tout l'essentiel sur une page.
pub fn ai_brief(brand: &str, doc: &HubDoc) -> String {
    let mut out = format!("# Marque : {brand}\n\n## Couleurs\n");
    for c in &doc.styles.colors {
        out.push_str(&format!("- {} : {}\n", c.name, c.hex));
    }
    out.push_str(&format!(
        "\n## Typographies\n- Titres : {}\n- Textes : {}\n",
        doc.styles.fonts.display, doc.styles.fonts.body
    ));
    for p in &doc.pages {
        let mut section = String::new();
        for b in &p.blocks {
            match &b.kind {
                BlockKind::Text { text } => section.push_str(&format!("{text}\n\n")),
                BlockKind::Keywords { words } => section.push_str(&format!("Mots-clés : {}\n\n", words.join(", "))),
                BlockKind::Scales { items } => {
                    for s in items {
                        let side = if s.value >= 0 { &s.high } else { &s.low };
                        section.push_str(&format!("- {} plutôt que {} ({} %)\n", side, if s.value >= 0 { &s.low } else { &s.high }, s.value.abs()));
                    }
                    section.push('\n');
                }
                BlockKind::DoDont { dos, donts } => {
                    for d in dos {
                        section.push_str(&format!("- À faire : {d}\n"));
                    }
                    for d in donts {
                        section.push_str(&format!("- À éviter : {d}\n"));
                    }
                    section.push('\n');
                }
                BlockKind::Quote { text, .. } => section.push_str(&format!("> {text}\n\n")),
                _ => {}
            }
        }
        if !section.trim().is_empty() {
            out.push_str(&format!("\n## {}\n{}", p.title, section));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{forms::DimensionScore, moodboard};

    fn profile() -> Profile {
        Profile {
            scores: vec![DimensionScore { key: "moderne".into(), low: "Classique".into(), high: "Moderne".into(), value: -40 }],
            keywords: vec!["artisanal".into(), "chaleureux".into()],
        }
    }

    #[test]
    fn draft_uses_what_the_project_knows() {
        let d = moodboard::archetype("artisan").unwrap();
        let p = profile();
        let doc = draft(&Seed { brand: "Lumen", direction: Some(&d), profile: Some(&p), liked: vec![("https://x.test/a.jpg".into(), None)] });
        assert_eq!(doc.styles.colors[1].hex, "#C8553D");
        assert_eq!(doc.styles.fonts.display, "Fraunces");
        assert!(doc.pages.iter().any(|p| p.id == "photographie"));
        assert!(validate(&doc).is_ok());
        let json = serde_json::to_value(&doc).unwrap();
        let back: HubDoc = serde_json::from_value(json).unwrap();
        assert_eq!(back, doc);
    }

    #[test]
    fn draft_without_moodboard_still_works() {
        let doc = draft(&Seed { brand: "X", direction: None, profile: None, liked: vec![] });
        assert!(validate(&doc).is_ok());
        assert!(!doc.pages.iter().any(|p| p.id == "photographie"));
    }

    #[test]
    fn rejects_bad_documents() {
        let mut doc = draft(&Seed { brand: "X", direction: None, profile: None, liked: vec![] });
        doc.styles.colors[0].hex = "red".into();
        assert!(validate(&doc).is_err());
        let mut doc = draft(&Seed { brand: "X", direction: None, profile: None, liked: vec![] });
        doc.pages[0].blocks.push(Block { id: "z".into(), kind: BlockKind::Image { url: "javascript:alert(1)".into(), caption: String::new() } });
        assert!(validate(&doc).is_err());
        let mut doc = draft(&Seed { brand: "X", direction: None, profile: None, liked: vec![] });
        doc.pages.push(doc.pages[0].clone());
        assert!(validate(&doc).is_err());
    }

    #[test]
    fn ai_brief_contains_the_essentials() {
        let d = moodboard::archetype("artisan").unwrap();
        let p = profile();
        let doc = draft(&Seed { brand: "Lumen", direction: Some(&d), profile: Some(&p), liked: vec![] });
        let brief = ai_brief("Lumen", &doc);
        assert!(brief.contains("Terracotta : #C8553D"));
        assert!(brief.contains("Titres : Fraunces"));
        assert!(brief.contains("Classique plutôt que Moderne (40 %)"));
        assert!(brief.contains("À éviter : Déformer"));
    }
}
