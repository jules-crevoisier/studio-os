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
    }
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
            s("quiz", "Quiz de découverte", DECOUVERTE, Form, Client, after(&[])),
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
            s("satisfaction", "Questionnaire de satisfaction", LIVRAISON, Form, Client, after(&["livraison"])),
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

/// Tous les templates intégrés, indexés par identifiant.
pub fn builtin() -> Vec<(&'static str, ProcessTemplate)> {
    vec![("identite-de-marque", brand_identity())]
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
