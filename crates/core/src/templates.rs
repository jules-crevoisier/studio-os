//! Templates de process fournis avec l'app. Le studio peut les dupliquer et
//! les modifier ; ceux-ci servent de point de départ.

use crate::process::{Audience, ProcessTemplate, StepKind, StepTemplate, Trigger};

const DECOUVERTE: &str = "Découverte";
const STRATEGIE: &str = "Stratégie";
const DESIGN: &str = "Design";
const LIVRAISON: &str = "Livraison";

fn s(
    key: &str,
    title: &str,
    stage: &str,
    kind: StepKind,
    audience: Audience,
    trigger: Trigger,
) -> StepTemplate {
    StepTemplate {
        key: key.into(),
        title: title.into(),
        stage: stage.into(),
        kind,
        audience,
        trigger,
        form: None,
    }
}

fn with_form(mut step: StepTemplate, form: &str) -> StepTemplate {
    step.form = Some(form.into());
    step
}

fn after(keys: &[&str]) -> Trigger {
    Trigger::After {
        steps: keys.iter().map(|k| k.to_string()).collect(),
    }
}

/// Process complet d'un projet d'identité de marque, du premier contact à
/// l'offboarding.
pub fn brand_identity() -> ProcessTemplate {
    use Audience::*;
    use StepKind::*;
    ProcessTemplate {
        name: "Identité de marque".into(),
        stages: vec![
            DECOUVERTE.into(),
            STRATEGIE.into(),
            DESIGN.into(),
            LIVRAISON.into(),
        ],
        steps: vec![
            with_form(s("quiz", "Quiz de découverte", DECOUVERTE, Form, Client, after(&[])), "quiz-decouverte"),
            s("appel", "Appel de découverte", DECOUVERTE, Call, Studio, after(&["quiz"])),
            s("proposition", "Proposition", DECOUVERTE, Proposal, Client, after(&["appel"])),
            s("contrat", "Contrat", DECOUVERTE, Contract, Client, after(&["proposition"])),
            s("acompte", "Facture d'acompte", DECOUVERTE, Invoice, Client, after(&["contrat"])),
            s(
                "relance_acompte",
                "Relance acompte",
                DECOUVERTE,
                Task,
                Studio,
                Trigger::Delay { steps: vec!["contrat".into()], days: 7 },
            ),
            s("onboarding", "Onboarding", STRATEGIE, Onboarding, Client, after(&["acompte"])),
            s("strategie", "Stratégie de marque", STRATEGIE, Document, Studio, after(&["onboarding"])),
            s("validation_strategie", "Validation de la stratégie", STRATEGIE, Approval, Client, after(&["strategie"])),
            s("moodboards", "Moodboards et stylescapes", DESIGN, Moodboard, Client, after(&["validation_strategie"])),
            s("round_1", "Round de design 1", DESIGN, Review, Client, after(&["moodboards"])),
            s("round_2", "Round de design 2", DESIGN, Review, Client, after(&["round_1"])),
            s("validation_finale", "Validation finale", DESIGN, Approval, Client, after(&["round_2"])),
            s("solde", "Facture de solde", LIVRAISON, Invoice, Client, after(&["validation_finale"])),
            s("livraison", "Brand Hub et fichiers finaux", LIVRAISON, Delivery, Client, after(&["solde"])),
            with_form(s("satisfaction", "Questionnaire de satisfaction", LIVRAISON, Form, Client, after(&["livraison"])), "satisfaction"),
            s(
                "suivi_3_mois",
                "Prise de nouvelles à 3 mois",
                LIVRAISON,
                Task,
                Studio,
                Trigger::Delay { steps: vec!["livraison".into()], days: 90 },
            ),
        ],
    }
}

/// Projet de site web : cadrage, maquettes, développement, mise en ligne.
pub fn website() -> ProcessTemplate {
    use Audience::*;
    use StepKind::*;
    const CADRAGE: &str = "Cadrage";
    const MAQUETTES: &str = "Maquettes";
    const DEV: &str = "Développement";
    const MISE_EN_LIGNE: &str = "Mise en ligne";
    ProcessTemplate {
        name: "Site web".into(),
        stages: vec![CADRAGE.into(), MAQUETTES.into(), DEV.into(), MISE_EN_LIGNE.into()],
        steps: vec![
            with_form(s("quiz", "Quiz de découverte", CADRAGE, Form, Client, after(&[])), "quiz-decouverte"),
            s("appel", "Atelier de cadrage", CADRAGE, Call, Studio, after(&["quiz"])),
            s("proposition", "Proposition et devis", CADRAGE, Proposal, Client, after(&["appel"])),
            s("contrat", "Contrat", CADRAGE, Contract, Client, after(&["proposition"])),
            s("acompte", "Facture d'acompte", CADRAGE, Invoice, Client, after(&["contrat"])),
            s("acces", "Accès et contenus", CADRAGE, Onboarding, Client, after(&["acompte"])),
            s("arborescence", "Arborescence et parcours", MAQUETTES, Document, Studio, after(&["acces"])),
            s("validation_arbo", "Validation de l'arborescence", MAQUETTES, Approval, Client, after(&["arborescence"])),
            s("maquettes", "Maquettes desktop et mobile", MAQUETTES, Review, Client, after(&["validation_arbo"])),
            s("validation_maquettes", "Validation des maquettes", MAQUETTES, Approval, Client, after(&["maquettes"])),
            s("integration", "Intégration", DEV, Task, Studio, after(&["validation_maquettes"])),
            s("recette", "Recette sur le site de test", DEV, Review, Client, after(&["integration"])),
            s("solde", "Facture de solde", MISE_EN_LIGNE, Invoice, Client, after(&["recette"])),
            s("mise_en_ligne", "Mise en ligne", MISE_EN_LIGNE, Task, Studio, after(&["solde"])),
            s("formation", "Prise en main de l'administration", MISE_EN_LIGNE, Delivery, Client, after(&["mise_en_ligne"])),
            s(
                "suivi_1_mois",
                "Point à un mois",
                MISE_EN_LIGNE,
                Task,
                Studio,
                Trigger::Delay { steps: vec!["mise_en_ligne".into()], days: 30 },
            ),
        ],
    }
}

/// Tous les templates intégrés, indexés par identifiant.
pub fn builtin() -> Vec<(&'static str, ProcessTemplate)> {
    vec![("identite-de-marque", brand_identity()), ("site-web", website())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_templates_are_valid() {
        for (id, t) in builtin() {
            t.validate().unwrap_or_else(|e| panic!("{id}: {e}"));
        }
    }
}

// ---------- Questionnaires intégrés ----------

use crate::forms::{Choice, Condition, Dimension, FormDefinition, Question, QuestionKind, Section};

fn c(id: &str, label: &str, scores: &[(&str, i32)], keywords: &[&str]) -> Choice {
    Choice {
        id: id.into(),
        label: label.into(),
        image: None,
        scores: scores.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        keywords: keywords.iter().map(|k| k.to_string()).collect(),
    }
}

fn q(id: &str, label: &str, required: bool, kind: QuestionKind) -> Question {
    Question { id: id.into(), label: label.into(), help: String::new(), required, kind, show_if: None }
}

fn scale(id: &str, label: &str, low: &str, high: &str, dim: &str) -> Question {
    q(
        id,
        label,
        true,
        QuestionKind::Scale { min: 1, max: 7, low_label: low.into(), high_label: high.into(), dimension: Some(dim.into()) },
    )
}

/// Quiz de découverte envoyé au client en début de projet. Le profil obtenu
/// alimente la proposition, la stratégie et les moodboards automatiques.
pub fn discovery_quiz() -> FormDefinition {
    let dims = [
        ("moderne", "Classique", "Moderne"),
        ("expressif", "Sobre", "Expressive"),
        ("premium", "Accessible", "Premium"),
        ("ludique", "Sérieuse", "Ludique"),
        ("riche", "Minimaliste", "Riche en détails"),
    ];
    let mut logo_url = q("logo_actuel", "Lien vers votre logo actuel", false, QuestionKind::Url);
    logo_url.show_if = Some(Condition::Chose { question: "a_logo".into(), choice: "oui".into() });
    let mut garder = q(
        "garder_logo",
        "Que souhaitez-vous en faire ?",
        true,
        QuestionKind::SingleChoice {
            options: vec![
                c("garder", "Le garder tel quel", &[], &[]),
                c("moderniser", "Le moderniser", &[], &[]),
                c("refaire", "Repartir de zéro", &[], &[]),
            ],
        },
    );
    garder.show_if = Some(Condition::Chose { question: "a_logo".into(), choice: "oui".into() });

    FormDefinition {
        title: "Quiz de découverte de marque".into(),
        intro: "Une quinzaine de minutes pour nous aider à comprendre votre marque. Il n'y a pas de mauvaise réponse : fiez-vous à votre instinct.".into(),
        dimensions: dims
            .iter()
            .map(|(k, l, h)| Dimension { key: k.to_string(), low: l.to_string(), high: h.to_string() })
            .collect(),
        sections: vec![
            Section {
                title: "Votre activité".into(),
                questions: vec![
                    q("nom", "Nom de la marque", true, QuestionKind::ShortText),
                    q("activite", "Que faites-vous, en deux ou trois phrases ?", true, QuestionKind::LongText),
                    q("site", "Site web actuel", false, QuestionKind::Url),
                    q("cible", "Qui sont vos clients idéaux ?", true, QuestionKind::LongText),
                    q("concurrents", "Citez deux ou trois concurrents ou marques que vous admirez", false, QuestionKind::LongText),
                    q(
                        "valeurs",
                        "Quelles valeurs vous décrivent le mieux ? (3 maximum)",
                        true,
                        QuestionKind::MultiChoice {
                            max: Some(3),
                            options: vec![
                                c("confiance", "Confiance", &[("ludique", -5)], &["fiable"]),
                                c("audace", "Audace", &[("expressif", 8)], &["audacieux"]),
                                c("simplicite", "Simplicité", &[("riche", -8)], &["épuré"]),
                                c("artisanat", "Artisanat", &[("moderne", -6), ("riche", 4)], &["artisanal", "texture"]),
                                c("innovation", "Innovation", &[("moderne", 8)], &["technologique"]),
                                c("chaleur", "Chaleur", &[("ludique", 4)], &["chaleureux"]),
                                c("excellence", "Excellence", &[("premium", 8)], &["raffiné"]),
                                c("engagement", "Engagement", &[], &["authentique", "nature"]),
                            ],
                        },
                    ),
                ],
            },
            Section {
                title: "Personnalité".into(),
                questions: vec![
                    scale("p_moderne", "Votre marque est plutôt…", "Classique, intemporelle", "Moderne, dans l'air du temps", "moderne"),
                    scale("p_expressif", "Elle s'exprime de façon…", "Discrète, posée", "Expressive, affirmée", "expressif"),
                    scale("p_premium", "Elle se positionne…", "Accessible à tous", "Haut de gamme", "premium"),
                    scale("p_ludique", "Son ton est…", "Sérieux, expert", "Léger, ludique", "ludique"),
                    q(
                        "personne",
                        "Si votre marque était une personne, ce serait…",
                        true,
                        QuestionKind::SingleChoice {
                            options: vec![
                                c("sage", "Un expert qui partage son savoir", &[("ludique", -8), ("expressif", -3)], &["éditorial"]),
                                c("createur", "Un créateur inventif", &[("moderne", 6), ("expressif", 6)], &["créatif", "coloré"]),
                                c("protecteur", "Un ami bienveillant", &[("ludique", 3), ("premium", -4)], &["doux", "chaleureux"]),
                                c("leader", "Un leader charismatique", &[("premium", 8), ("expressif", 4)], &["luxe", "contraste"]),
                                c("explorateur", "Un aventurier libre", &[("expressif", 6), ("riche", 3)], &["nature", "aventure"]),
                                c("amuseur", "Un boute-en-train", &[("ludique", 10), ("expressif", 6)], &["ludique", "pop"]),
                            ],
                        },
                    ),
                ],
            },
            Section {
                title: "Goûts visuels".into(),
                questions: vec![
                    q(
                        "typo",
                        "Quelle écriture vous attire le plus ?",
                        true,
                        QuestionKind::ImageChoice {
                            multiple: false,
                            options: vec![
                                c("serif", "Élégante, à empattements", &[("moderne", -8), ("premium", 6)], &["serif", "élégant"]),
                                c("grotesk", "Nette et neutre", &[("moderne", 6), ("riche", -6)], &["sans serif", "minimal"]),
                                c("geometrique", "Géométrique, construite", &[("moderne", 8)], &["géométrique"]),
                                c("manuscrite", "Manuscrite, personnelle", &[("ludique", 6), ("riche", 4)], &["manuscrit", "fait main"]),
                                c("display", "Grasse et expressive", &[("expressif", 10)], &["typographie bold"]),
                            ],
                        },
                    ),
                    q(
                        "couleurs",
                        "Quelles familles de couleurs vous parlent ? (3 maximum)",
                        true,
                        QuestionKind::MultiChoice {
                            max: Some(3),
                            options: vec![
                                c("neutres", "Neutres et terre", &[("expressif", -6)], &["beige", "terre"]),
                                c("noir_blanc", "Noir et blanc", &[("riche", -6), ("premium", 4)], &["monochrome"]),
                                c("pastels", "Pastels", &[("ludique", 4), ("expressif", -2)], &["pastel"]),
                                c("vives", "Couleurs vives", &[("expressif", 10), ("ludique", 4)], &["couleurs vives"]),
                                c("profondes", "Couleurs profondes", &[("premium", 6)], &["vert forêt", "bleu nuit", "bordeaux"]),
                                c("metal", "Métallisés", &[("premium", 10)], &["doré", "métal"]),
                            ],
                        },
                    ),
                    q(
                        "ambiance",
                        "Quelle ambiance correspond le mieux ?",
                        true,
                        QuestionKind::ImageChoice {
                            multiple: false,
                            options: vec![
                                c("epure", "Épurée, beaucoup d'espace", &[("riche", -10)], &["minimaliste", "espace blanc"]),
                                c("editorial", "Éditoriale, magazine", &[("premium", 6), ("moderne", 2)], &["éditorial", "magazine"]),
                                c("organique", "Organique, naturelle", &[("moderne", -4)], &["organique", "matières naturelles"]),
                                c("graphique", "Graphique, formes fortes", &[("expressif", 8), ("moderne", 6)], &["formes graphiques"]),
                                c("retro", "Rétro, vintage", &[("moderne", -10), ("riche", 6)], &["vintage", "rétro"]),
                            ],
                        },
                    ),
                    scale("p_riche", "Visuellement, vous préférez…", "Le strict nécessaire", "Des détails, des textures", "riche"),
                ],
            },
            Section {
                title: "Le projet".into(),
                questions: vec![
                    q(
                        "livrables",
                        "De quoi avez-vous besoin ?",
                        true,
                        QuestionKind::MultiChoice {
                            max: None,
                            options: vec![
                                c("logo", "Logo", &[], &[]),
                                c("identite", "Identité visuelle complète", &[], &[]),
                                c("charte", "Charte graphique", &[], &[]),
                                c("site", "Site web", &[], &[]),
                                c("packaging", "Packaging", &[], &[]),
                                c("print", "Supports imprimés", &[], &[]),
                                c("reseaux", "Réseaux sociaux", &[], &[]),
                            ],
                        },
                    ),
                    q(
                        "a_logo",
                        "Avez-vous déjà un logo ?",
                        true,
                        QuestionKind::SingleChoice { options: vec![c("oui", "Oui", &[], &[]), c("non", "Non", &[], &[])] },
                    ),
                    logo_url,
                    garder,
                    q(
                        "budget",
                        "Budget envisagé",
                        true,
                        QuestionKind::SingleChoice {
                            options: vec![
                                c("b1", "Moins de 2 000 €", &[], &[]),
                                c("b2", "2 000 à 5 000 €", &[], &[]),
                                c("b3", "5 000 à 10 000 €", &[], &[]),
                                c("b4", "Plus de 10 000 €", &[], &[]),
                            ],
                        },
                    ),
                    q("echeance", "Date idéale de lancement", false, QuestionKind::ShortText),
                    q("autre", "Autre chose à nous dire ?", false, QuestionKind::LongText),
                ],
            },
        ],
    }
}

/// Questionnaire de satisfaction envoyé à la livraison.
pub fn satisfaction_survey() -> FormDefinition {
    FormDefinition {
        title: "Votre avis sur notre collaboration".into(),
        intro: "Deux minutes pour nous aider à progresser.".into(),
        dimensions: vec![],
        sections: vec![Section {
            title: "Votre avis".into(),
            questions: vec![
                q(
                    "note",
                    "Recommanderiez-vous le studio ? (0 à 10)",
                    true,
                    QuestionKind::Scale { min: 0, max: 10, low_label: "Pas du tout".into(), high_label: "Absolument".into(), dimension: None },
                ),
                q("aime", "Qu'avez-vous le plus apprécié ?", false, QuestionKind::LongText),
                q("ameliorer", "Que pourrions-nous améliorer ?", false, QuestionKind::LongText),
                q(
                    "temoignage_ok",
                    "Pouvons-nous publier votre avis comme témoignage ?",
                    true,
                    QuestionKind::SingleChoice { options: vec![c("oui", "Oui", &[], &[]), c("non", "Non", &[], &[])] },
                ),
            ],
        }],
    }
}

/// Questionnaires intégrés, indexés par identifiant.
pub fn builtin_forms() -> Vec<(&'static str, FormDefinition)> {
    vec![("quiz-decouverte", discovery_quiz()), ("satisfaction", satisfaction_survey())]
}

#[cfg(test)]
mod form_tests {
    use super::*;

    #[test]
    fn builtin_forms_are_valid() {
        for (id, f) in builtin_forms() {
            f.validate().unwrap_or_else(|e| panic!("{id}: {e}"));
        }
    }

    #[test]
    fn process_forms_exist() {
        let forms: Vec<_> = builtin_forms().into_iter().map(|(id, _)| id).collect();
        for (_, t) in builtin() {
            for s in t.steps.iter().filter_map(|s| s.form.as_deref()) {
                assert!(forms.contains(&s), "formulaire inconnu : {s}");
            }
        }
    }
}
