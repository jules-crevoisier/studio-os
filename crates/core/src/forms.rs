//! Questionnaires et quiz clients : questions conditionnelles, choix
//! visuels, curseurs, et calcul d'un profil de marque à partir des réponses.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormDefinition {
    pub title: String,
    #[serde(default)]
    pub intro: String,
    /// Axes de scoring (ex. `classique_moderne`), avec leurs libellés aux deux extrêmes.
    #[serde(default)]
    pub dimensions: Vec<Dimension>,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dimension {
    pub key: String,
    pub low: String,
    pub high: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub title: String,
    pub questions: Vec<Question>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub help: String,
    #[serde(default)]
    pub required: bool,
    #[serde(flatten)]
    pub kind: QuestionKind,
    /// La question n'apparaît que si la condition est remplie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_if: Option<Condition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QuestionKind {
    ShortText,
    LongText,
    Email,
    Url,
    SingleChoice { options: Vec<Choice> },
    MultiChoice { options: Vec<Choice>, #[serde(default)] max: Option<usize> },
    /// Choix entre images (« laquelle vous parle le plus ? »).
    ImageChoice { options: Vec<Choice>, #[serde(default)] multiple: bool },
    /// Curseur entre deux pôles, alimente directement une dimension.
    Scale { min: i32, max: i32, low_label: String, high_label: String, #[serde(default)] dimension: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Points ajoutés aux dimensions quand ce choix est retenu.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scores: BTreeMap<String, i32>,
    /// Mots-clés qui alimentent la recherche de moodboard.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Condition {
    /// La réponse à `question` contient le choix `choice`.
    Chose { question: String, choice: String },
    /// `question` a reçu une réponse non vide.
    Answered { question: String },
}

/// Réponse brute à une question.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Answer {
    Number(i32),
    Text(String),
    Many(Vec<String>),
}

pub type Answers = HashMap<String, Answer>;

impl Answer {
    fn is_empty(&self) -> bool {
        match self {
            Answer::Number(_) => false,
            Answer::Text(t) => t.trim().is_empty(),
            Answer::Many(v) => v.is_empty(),
        }
    }

    fn choices(&self) -> Vec<&str> {
        match self {
            Answer::Text(t) => vec![t.as_str()],
            Answer::Many(v) => v.iter().map(String::as_str).collect(),
            Answer::Number(_) => vec![],
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum FormError {
    #[error("identifiant de question en double : `{0}`")]
    DuplicateQuestion(String),
    #[error("la question `{0}` dépend d'une question inconnue ou placée après elle")]
    BadCondition(String),
    #[error("dimension inconnue `{dimension}` dans `{question}`")]
    UnknownDimension { question: String, dimension: String },
    #[error("la question `{0}` n'a pas de choix")]
    NoChoices(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnswerError {
    pub question: String,
    pub message: String,
}

impl FormDefinition {
    pub fn questions(&self) -> impl Iterator<Item = &Question> {
        self.sections.iter().flat_map(|s| s.questions.iter())
    }

    /// Vérifie la cohérence du formulaire (à l'enregistrement d'un template).
    pub fn validate(&self) -> Result<(), FormError> {
        let dims: HashSet<&str> = self.dimensions.iter().map(|d| d.key.as_str()).collect();
        let mut seen: HashSet<&str> = HashSet::new();
        for q in self.questions() {
            if let Some(c) = &q.show_if {
                let target = match c {
                    Condition::Chose { question, .. } | Condition::Answered { question } => question,
                };
                if !seen.contains(target.as_str()) {
                    return Err(FormError::BadCondition(q.id.clone()));
                }
            }
            if !seen.insert(q.id.as_str()) {
                return Err(FormError::DuplicateQuestion(q.id.clone()));
            }
            let check_dim = |d: &str| {
                if dims.contains(d) {
                    Ok(())
                } else {
                    Err(FormError::UnknownDimension { question: q.id.clone(), dimension: d.to_string() })
                }
            };
            match &q.kind {
                QuestionKind::SingleChoice { options }
                | QuestionKind::MultiChoice { options, .. }
                | QuestionKind::ImageChoice { options, .. } => {
                    if options.is_empty() {
                        return Err(FormError::NoChoices(q.id.clone()));
                    }
                    for o in options {
                        for d in o.scores.keys() {
                            check_dim(d)?;
                        }
                    }
                }
                QuestionKind::Scale { dimension: Some(d), .. } => check_dim(d)?,
                _ => {}
            }
        }
        Ok(())
    }

    fn condition_met(&self, c: &Condition, answers: &Answers) -> bool {
        match c {
            Condition::Answered { question } => answers.get(question).is_some_and(|a| !a.is_empty()),
            Condition::Chose { question, choice } => answers
                .get(question)
                .is_some_and(|a| a.choices().contains(&choice.as_str())),
        }
    }

    /// Questions affichées compte tenu des réponses déjà données.
    pub fn visible_questions<'a>(&'a self, answers: &Answers) -> Vec<&'a Question> {
        let mut visible: HashSet<&str> = HashSet::new();
        let mut out = Vec::new();
        for q in self.questions() {
            let shown = match &q.show_if {
                None => true,
                Some(c) => {
                    let target = match c {
                        Condition::Chose { question, .. } | Condition::Answered { question } => question,
                    };
                    visible.contains(target.as_str()) && self.condition_met(c, answers)
                }
            };
            if shown {
                visible.insert(q.id.as_str());
                out.push(q);
            }
        }
        out
    }

    /// Valide les réponses à la soumission. Les réponses aux questions
    /// masquées sont ignorées.
    pub fn check_answers(&self, answers: &Answers) -> Vec<AnswerError> {
        let mut errors = Vec::new();
        let err = |q: &Question, m: &str| AnswerError { question: q.id.clone(), message: m.to_string() };
        for q in self.visible_questions(answers) {
            let a = answers.get(&q.id).filter(|a| !a.is_empty());
            let Some(a) = a else {
                if q.required {
                    errors.push(err(q, "réponse obligatoire"));
                }
                continue;
            };
            let ok = match (&q.kind, a) {
                (QuestionKind::ShortText | QuestionKind::LongText, Answer::Text(_)) => Ok(()),
                (QuestionKind::Email, Answer::Text(t)) => {
                    if t.contains('@') { Ok(()) } else { Err("e-mail invalide") }
                }
                (QuestionKind::Url, Answer::Text(t)) => {
                    if t.contains('.') { Ok(()) } else { Err("adresse invalide") }
                }
                (QuestionKind::SingleChoice { options }, Answer::Text(c))
                | (QuestionKind::ImageChoice { options, multiple: false }, Answer::Text(c)) => {
                    if options.iter().any(|o| &o.id == c) { Ok(()) } else { Err("choix inconnu") }
                }
                (QuestionKind::MultiChoice { options, .. }, Answer::Many(cs))
                | (QuestionKind::ImageChoice { options, multiple: true }, Answer::Many(cs)) => {
                    let max = match &q.kind {
                        QuestionKind::MultiChoice { max, .. } => *max,
                        _ => None,
                    };
                    if !cs.iter().all(|c| options.iter().any(|o| &o.id == c)) {
                        Err("choix inconnu")
                    } else if max.is_some_and(|m| cs.len() > m) {
                        Err("trop de choix")
                    } else {
                        Ok(())
                    }
                }
                (QuestionKind::Scale { min, max, .. }, Answer::Number(n)) => {
                    if n >= min && n <= max { Ok(()) } else { Err("valeur hors limites") }
                }
                _ => Err("format de réponse invalide"),
            };
            if let Err(m) = ok {
                errors.push(err(q, m));
            }
        }
        errors
    }

    /// Calcule le profil de marque : score de chaque dimension ramené entre
    /// -100 (pôle « low ») et +100 (pôle « high »), et mots-clés retenus.
    pub fn profile(&self, answers: &Answers) -> Profile {
        let mut raw: BTreeMap<String, (f64, f64)> = BTreeMap::new(); // (somme, amplitude max)
        let mut keywords: Vec<String> = Vec::new();
        for q in self.visible_questions(answers) {
            let Some(a) = answers.get(&q.id) else { continue };
            match &q.kind {
                QuestionKind::SingleChoice { options }
                | QuestionKind::MultiChoice { options, .. }
                | QuestionKind::ImageChoice { options, .. } => {
                    // Amplitude : le plus gros score possible sur chaque dimension pour cette question.
                    let mut amp: BTreeMap<&str, i32> = BTreeMap::new();
                    for o in options {
                        for (d, v) in &o.scores {
                            let e = amp.entry(d.as_str()).or_default();
                            *e = (*e).max(v.abs());
                        }
                    }
                    let chosen = a.choices();
                    let n_chosen = chosen.len().max(1) as f64;
                    for (d, m) in amp {
                        raw.entry(d.to_string()).or_default().1 += m as f64;
                    }
                    for o in options.iter().filter(|o| chosen.contains(&o.id.as_str())) {
                        for (d, v) in &o.scores {
                            // Plusieurs choix se partagent le poids de la question.
                            raw.entry(d.clone()).or_default().0 += *v as f64 / n_chosen;
                        }
                        for k in &o.keywords {
                            if !keywords.contains(k) {
                                keywords.push(k.clone());
                            }
                        }
                    }
                }
                QuestionKind::Scale { min, max, dimension: Some(d), .. } => {
                    if let Answer::Number(n) = a {
                        let mid = (*min + *max) as f64 / 2.0;
                        let half = ((*max - *min) as f64 / 2.0).max(1.0);
                        let e = raw.entry(d.clone()).or_default();
                        e.0 += (*n as f64 - mid) / half * 10.0;
                        e.1 += 10.0;
                    }
                }
                _ => {}
            }
        }
        let scores = self
            .dimensions
            .iter()
            .map(|d| {
                let (sum, amp) = raw.get(&d.key).copied().unwrap_or_default();
                let v = if amp > 0.0 { (sum / amp * 100.0).round() as i32 } else { 0 };
                DimensionScore {
                    key: d.key.clone(),
                    low: d.low.clone(),
                    high: d.high.clone(),
                    value: v.clamp(-100, 100),
                }
            })
            .collect();
        Profile { scores, keywords }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DimensionScore {
    pub key: String,
    pub low: String,
    pub high: String,
    /// De -100 (tout `low`) à +100 (tout `high`).
    pub value: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub scores: Vec<DimensionScore>,
    pub keywords: Vec<String>,
}

impl Profile {
    /// Résumé lisible : les traits les plus marqués d'abord.
    pub fn summary(&self) -> Vec<String> {
        let mut s: Vec<&DimensionScore> = self.scores.iter().filter(|d| d.value.abs() >= 20).collect();
        s.sort_by_key(|d| -d.value.abs());
        s.iter()
            .map(|d| {
                let pole = if d.value > 0 { &d.high } else { &d.low };
                let force = if d.value.abs() >= 60 { "très " } else { "" };
                format!("{force}{}", pole.to_lowercase())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(id: &str, scores: &[(&str, i32)], kw: &[&str]) -> Choice {
        Choice {
            id: id.into(),
            label: id.into(),
            image: None,
            scores: scores.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            keywords: kw.iter().map(|k| k.to_string()).collect(),
        }
    }

    fn q(id: &str, kind: QuestionKind, required: bool, show_if: Option<Condition>) -> Question {
        Question { id: id.into(), label: id.into(), help: String::new(), required, kind, show_if }
    }

    fn form() -> FormDefinition {
        FormDefinition {
            title: "t".into(),
            intro: String::new(),
            dimensions: vec![Dimension { key: "mod".into(), low: "Classique".into(), high: "Moderne".into() }],
            sections: vec![Section {
                title: "s".into(),
                questions: vec![
                    q("nom", QuestionKind::ShortText, true, None),
                    q(
                        "style",
                        QuestionKind::ImageChoice {
                            options: vec![
                                choice("serif", &[("mod", -10)], &["élégant"]),
                                choice("geo", &[("mod", 10)], &["géométrique", "épuré"]),
                            ],
                            multiple: false,
                        },
                        true,
                        None,
                    ),
                    q(
                        "a_logo",
                        QuestionKind::SingleChoice { options: vec![choice("oui", &[], &[]), choice("non", &[], &[])] },
                        true,
                        None,
                    ),
                    q(
                        "logo_url",
                        QuestionKind::Url,
                        true,
                        Some(Condition::Chose { question: "a_logo".into(), choice: "oui".into() }),
                    ),
                    q(
                        "curseur",
                        QuestionKind::Scale { min: 1, max: 5, low_label: "a".into(), high_label: "b".into(), dimension: Some("mod".into()) },
                        false,
                        None,
                    ),
                ],
            }],
        }
    }

    fn answers(pairs: &[(&str, Answer)]) -> Answers {
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }

    #[test]
    fn valid_form_and_bad_condition() {
        assert_eq!(form().validate(), Ok(()));
        let mut f = form();
        f.sections[0].questions.swap(2, 3);
        assert_eq!(f.validate(), Err(FormError::BadCondition("logo_url".into())));
    }

    #[test]
    fn conditional_question_only_required_when_visible() {
        let f = form();
        let base = answers(&[
            ("nom", Answer::Text("Lumen".into())),
            ("style", Answer::Text("geo".into())),
            ("a_logo", Answer::Text("non".into())),
        ]);
        assert!(f.check_answers(&base).is_empty());
        let mut with_logo = base.clone();
        with_logo.insert("a_logo".into(), Answer::Text("oui".into()));
        let errs = f.check_answers(&with_logo);
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].question, "logo_url");
    }

    #[test]
    fn rejects_unknown_choice_and_out_of_range() {
        let f = form();
        let a = answers(&[
            ("nom", Answer::Text("x".into())),
            ("style", Answer::Text("zzz".into())),
            ("a_logo", Answer::Text("non".into())),
            ("curseur", Answer::Number(9)),
        ]);
        let ids: Vec<_> = f.check_answers(&a).into_iter().map(|e| e.question).collect();
        assert_eq!(ids, vec!["style", "curseur"]);
    }

    #[test]
    fn profile_combines_choices_and_scales() {
        let f = form();
        let modern = answers(&[("style", Answer::Text("geo".into())), ("curseur", Answer::Number(5))]);
        let p = f.profile(&modern);
        assert_eq!(p.scores[0].value, 100);
        assert_eq!(p.keywords, vec!["géométrique", "épuré"]);
        assert_eq!(p.summary(), vec!["très moderne"]);

        let mixed = answers(&[("style", Answer::Text("serif".into())), ("curseur", Answer::Number(4))]);
        // -10 + 5 sur une amplitude de 20 => -25
        assert_eq!(f.profile(&mixed).scores[0].value, -25);
    }
}
