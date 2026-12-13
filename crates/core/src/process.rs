//! Moteur de process : des étapes (stages) contenant des steps, chaque step
//! pouvant se déclencher automatiquement quand ses prérequis sont terminés.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Nature d'un step : détermine l'écran et l'action attendue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    /// Questionnaire ou quiz à remplir par le client.
    Form,
    /// Appel ou réunion à planifier.
    Call,
    Proposal,
    Contract,
    Invoice,
    /// Checklist d'onboarding (accès, fichiers existants, interlocuteurs).
    Onboarding,
    /// Document rédigé par le studio (stratégie, brief...).
    Document,
    Moodboard,
    /// Round de feedback sur le canvas.
    Review,
    /// Validation explicite par le client.
    Approval,
    Delivery,
    /// Tâche interne simple.
    Task,
}

/// Qui doit agir sur le step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    Client,
    Studio,
}

/// Quand un step verrouillé devient disponible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Trigger {
    /// Déverrouillé à la main par le studio.
    Manual,
    /// Dès que tous les steps listés sont terminés.
    After { steps: Vec<String> },
    /// N jours après la fin de tous les steps listés.
    Delay { steps: Vec<String>, days: i64 },
}

impl Trigger {
    fn dependencies(&self) -> &[String] {
        match self {
            Trigger::Manual => &[],
            Trigger::After { steps } | Trigger::Delay { steps, .. } => steps,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepTemplate {
    /// Identifiant stable dans le template (ex. `quiz`, `contrat`).
    pub key: String,
    pub title: String,
    pub stage: String,
    pub kind: StepKind,
    pub audience: Audience,
    pub trigger: Trigger,
    /// Questionnaire associé (identifiant d'un formulaire), pour les steps `Form`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessTemplate {
    pub name: String,
    /// Étapes dans l'ordre d'affichage.
    pub stages: Vec<String>,
    pub steps: Vec<StepTemplate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Locked,
    Ready,
    InProgress,
    Done,
    Skipped,
}

impl StepStatus {
    pub fn is_finished(self) -> bool {
        matches!(self, StepStatus::Done | StepStatus::Skipped)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            StepStatus::Locked => "locked",
            StepStatus::Ready => "ready",
            StepStatus::InProgress => "in_progress",
            StepStatus::Done => "done",
            StepStatus::Skipped => "skipped",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "locked" => StepStatus::Locked,
            "ready" => StepStatus::Ready,
            "in_progress" => StepStatus::InProgress,
            "done" => StepStatus::Done,
            "skipped" => StepStatus::Skipped,
            _ => return None,
        })
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProcessError {
    #[error("le step `{0}` apparaît plusieurs fois")]
    DuplicateStep(String),
    #[error("le step `{step}` dépend de `{missing}`, qui n'existe pas")]
    UnknownDependency { step: String, missing: String },
    #[error("le step `{step}` est rattaché à l'étape inconnue `{stage}`")]
    UnknownStage { step: String, stage: String },
    #[error("cycle de dépendances autour de `{0}`")]
    Cycle(String),
    #[error("délai négatif sur `{0}`")]
    NegativeDelay(String),
    #[error("le process doit avoir un nom")]
    EmptyName,
    #[error("une phase n'a pas de nom")]
    EmptyStage,
    #[error("la phase « {0} » existe deux fois")]
    DuplicateStage(String),
    #[error("une étape de la phase « {0} » n'a pas de titre")]
    EmptyTitle(String),
    #[error("clé d'étape invalide : `{0}`")]
    BadKey(String),
    #[error("le délai de « {0} » dépasse un an")]
    DelayTooLong(String),
    #[error("trop d'éléments (au plus {MAX_STAGES} phases et {MAX_STEPS} étapes)")]
    TooLarge,
}

pub const MAX_STAGES: usize = 12;
pub const MAX_STEPS: usize = 150;

impl ProcessTemplate {
    /// Vérifie qu'un template est exécutable : clés uniques, dépendances
    /// existantes, étapes connues, aucun cycle.
    pub fn validate(&self) -> Result<(), ProcessError> {
        let stages: HashSet<&str> = self.stages.iter().map(String::as_str).collect();
        let mut keys = HashSet::new();
        for s in &self.steps {
            if !keys.insert(s.key.as_str()) {
                return Err(ProcessError::DuplicateStep(s.key.clone()));
            }
            if !stages.contains(s.stage.as_str()) {
                return Err(ProcessError::UnknownStage {
                    step: s.key.clone(),
                    stage: s.stage.clone(),
                });
            }
            if let Trigger::Delay { days, .. } = s.trigger {
                if days < 0 {
                    return Err(ProcessError::NegativeDelay(s.key.clone()));
                }
            }
        }
        for s in &self.steps {
            for d in s.trigger.dependencies() {
                if !keys.contains(d.as_str()) {
                    return Err(ProcessError::UnknownDependency {
                        step: s.key.clone(),
                        missing: d.clone(),
                    });
                }
            }
        }
        self.check_acyclic()
    }

    /// Validation d'un process modifié par un studio : en plus de [`validate`],
    /// noms et titres non vides, phases uniques, clés simples, délais bornés.
    pub fn validate_editable(&self) -> Result<(), ProcessError> {
        if self.name.trim().is_empty() {
            return Err(ProcessError::EmptyName);
        }
        if self.stages.len() > MAX_STAGES || self.steps.len() > MAX_STEPS {
            return Err(ProcessError::TooLarge);
        }
        let mut seen = HashSet::new();
        for st in &self.stages {
            if st.trim().is_empty() {
                return Err(ProcessError::EmptyStage);
            }
            if !seen.insert(st.trim().to_lowercase()) {
                return Err(ProcessError::DuplicateStage(st.clone()));
            }
        }
        for s in &self.steps {
            let ok_key = !s.key.is_empty()
                && s.key.len() <= 40
                && s.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
            if !ok_key {
                return Err(ProcessError::BadKey(s.key.clone()));
            }
            if s.title.trim().is_empty() {
                return Err(ProcessError::EmptyTitle(s.stage.clone()));
            }
            if let Trigger::Delay { days, .. } = s.trigger {
                if days > 365 {
                    return Err(ProcessError::DelayTooLong(s.title.clone()));
                }
            }
        }
        self.validate()
    }

    /// Retire un step et le supprime des prérequis des autres.
    pub fn remove_step(&mut self, key: &str) {
        self.steps.retain(|s| s.key != key);
        for s in &mut self.steps {
            if let Trigger::After { steps } | Trigger::Delay { steps, .. } = &mut s.trigger {
                steps.retain(|k| k != key);
            }
        }
    }

    /// Renomme une phase et y rattache ses steps.
    pub fn rename_stage(&mut self, old: &str, new: &str) {
        for st in &mut self.stages {
            if st == old {
                *st = new.to_string();
            }
        }
        for s in &mut self.steps {
            if s.stage == old {
                s.stage = new.to_string();
            }
        }
    }

    fn check_acyclic(&self) -> Result<(), ProcessError> {
        // Tri topologique de Kahn.
        let mut indegree: HashMap<&str, usize> =
            self.steps.iter().map(|s| (s.key.as_str(), 0)).collect();
        let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
        for s in &self.steps {
            for d in s.trigger.dependencies() {
                *indegree.get_mut(s.key.as_str()).expect("clé validée") += 1;
                children.entry(d.as_str()).or_default().push(s.key.as_str());
            }
        }
        let mut queue: Vec<&str> = indegree
            .iter()
            .filter(|(_, n)| **n == 0)
            .map(|(k, _)| *k)
            .collect();
        let mut seen = 0;
        while let Some(k) = queue.pop() {
            seen += 1;
            for c in children.get(k).into_iter().flatten() {
                let n = indegree.get_mut(c).expect("clé validée");
                *n -= 1;
                if *n == 0 {
                    queue.push(c);
                }
            }
        }
        if seen == self.steps.len() {
            Ok(())
        } else {
            let culprit = indegree
                .iter()
                .find(|(_, n)| **n > 0)
                .map(|(k, _)| k.to_string())
                .unwrap_or_default();
            Err(ProcessError::Cycle(culprit))
        }
    }

    /// Statut de départ de chaque step quand on lance le process sur un projet :
    /// les steps sans prérequis (hors `Manual`) sont prêts, les autres verrouillés.
    pub fn initial_statuses(&self) -> HashMap<String, StepStatus> {
        self.steps
            .iter()
            .map(|s| {
                let status = match &s.trigger {
                    Trigger::After { steps } if steps.is_empty() => StepStatus::Ready,
                    Trigger::Delay { steps, days } if steps.is_empty() && *days == 0 => {
                        StepStatus::Ready
                    }
                    _ => StepStatus::Locked,
                };
                (s.key.clone(), status)
            })
            .collect()
    }
}

/// État courant d'un step sur un projet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepState {
    pub status: StepStatus,
    pub finished_at: Option<DateTime<Utc>>,
}

/// Steps verrouillés qui doivent passer à `Ready` à l'instant `now`.
///
/// Appelé après chaque changement de statut et par la tâche de fond
/// périodique (pour les délais).
pub fn steps_to_unlock(
    template: &ProcessTemplate,
    states: &HashMap<String, StepState>,
    now: DateTime<Utc>,
) -> Vec<String> {
    let mut out = Vec::new();
    for s in &template.steps {
        let Some(state) = states.get(&s.key) else { continue };
        if state.status != StepStatus::Locked {
            continue;
        }
        let deps_done_at = |deps: &[String]| -> Option<Option<DateTime<Utc>>> {
            let mut latest: Option<DateTime<Utc>> = None;
            for d in deps {
                let st = states.get(d)?;
                if !st.status.is_finished() {
                    return None;
                }
                latest = latest.max(st.finished_at);
            }
            Some(latest)
        };
        let ready = match &s.trigger {
            Trigger::Manual => false,
            Trigger::After { steps } => deps_done_at(steps).is_some(),
            Trigger::Delay { steps, days } => match deps_done_at(steps) {
                None => false,
                Some(None) => true,
                Some(Some(t)) => now >= t + Duration::days(*days),
            },
        };
        if ready {
            out.push(s.key.clone());
        }
    }
    out
}

#[cfg(test)]
mod edit_tests {
    use super::*;
    use crate::templates::brand_identity;

    #[test]
    fn edition_valide_et_erreurs() {
        let mut t = brand_identity();
        assert_eq!(t.validate_editable(), Ok(()));
        t.remove_step("appel");
        assert_eq!(t.validate_editable(), Ok(()));
        assert!(t.steps.iter().all(|s| !matches!(&s.trigger, Trigger::After { steps } if steps.contains(&"appel".to_string()))));
        t.rename_stage("Design", "Création");
        assert!(t.steps.iter().any(|s| s.stage == "Création"));
        assert_eq!(t.validate_editable(), Ok(()));

        let mut bad = t.clone();
        bad.stages.push("création".into());
        assert_eq!(bad.validate_editable(), Err(ProcessError::DuplicateStage("création".into())));
        let mut bad = t.clone();
        bad.steps[0].title = "  ".into();
        assert!(matches!(bad.validate_editable(), Err(ProcessError::EmptyTitle(_))));
        let mut bad = t.clone();
        bad.steps[0].key = "Quiz !".into();
        assert!(matches!(bad.validate_editable(), Err(ProcessError::BadKey(_))));
        let mut bad = t.clone();
        bad.steps[1].trigger = Trigger::Delay { steps: vec![], days: 400 };
        assert!(matches!(bad.validate_editable(), Err(ProcessError::DelayTooLong(_))));
        let mut bad = t.clone();
        bad.stages.retain(|s| s != "Livraison");
        assert!(matches!(bad.validate_editable(), Err(ProcessError::UnknownStage { .. })));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(key: &str, trigger: Trigger) -> StepTemplate {
        StepTemplate {
            key: key.into(),
            title: key.into(),
            stage: "s".into(),
            kind: StepKind::Task,
            audience: Audience::Studio,
            trigger,
            form: None,
        }
    }

    fn after(keys: &[&str]) -> Trigger {
        Trigger::After {
            steps: keys.iter().map(|k| k.to_string()).collect(),
        }
    }

    fn tpl(steps: Vec<StepTemplate>) -> ProcessTemplate {
        ProcessTemplate {
            name: "t".into(),
            stages: vec!["s".into()],
            steps,
        }
    }

    fn state(status: StepStatus, at: Option<DateTime<Utc>>) -> StepState {
        StepState {
            status,
            finished_at: at,
        }
    }

    #[test]
    fn detects_cycle() {
        let t = tpl(vec![step("a", after(&["b"])), step("b", after(&["a"]))]);
        assert!(matches!(t.validate(), Err(ProcessError::Cycle(_))));
    }

    #[test]
    fn detects_unknown_dependency_and_duplicates() {
        let t = tpl(vec![step("a", after(&["zz"]))]);
        assert!(matches!(
            t.validate(),
            Err(ProcessError::UnknownDependency { .. })
        ));
        let t = tpl(vec![step("a", after(&[])), step("a", after(&[]))]);
        assert_eq!(t.validate(), Err(ProcessError::DuplicateStep("a".into())));
    }

    #[test]
    fn initial_statuses_open_roots_only() {
        let t = tpl(vec![
            step("a", after(&[])),
            step("b", after(&["a"])),
            step("m", Trigger::Manual),
        ]);
        let s = t.initial_statuses();
        assert_eq!(s["a"], StepStatus::Ready);
        assert_eq!(s["b"], StepStatus::Locked);
        assert_eq!(s["m"], StepStatus::Locked);
    }

    #[test]
    fn unlocks_when_all_dependencies_finished() {
        let t = tpl(vec![
            step("a", after(&[])),
            step("b", after(&[])),
            step("c", after(&["a", "b"])),
        ]);
        let now = Utc::now();
        let mut st = HashMap::from([
            ("a".to_string(), state(StepStatus::Done, Some(now))),
            ("b".to_string(), state(StepStatus::InProgress, None)),
            ("c".to_string(), state(StepStatus::Locked, None)),
        ]);
        assert!(steps_to_unlock(&t, &st, now).is_empty());
        st.insert("b".into(), state(StepStatus::Skipped, Some(now)));
        assert_eq!(steps_to_unlock(&t, &st, now), vec!["c".to_string()]);
    }

    #[test]
    fn delay_waits_for_the_given_days() {
        let t = tpl(vec![
            step("a", after(&[])),
            step(
                "relance",
                Trigger::Delay {
                    steps: vec!["a".into()],
                    days: 3,
                },
            ),
        ]);
        let done = Utc::now();
        let st = HashMap::from([
            ("a".to_string(), state(StepStatus::Done, Some(done))),
            ("relance".to_string(), state(StepStatus::Locked, None)),
        ]);
        assert!(steps_to_unlock(&t, &st, done + Duration::days(2)).is_empty());
        assert_eq!(
            steps_to_unlock(&t, &st, done + Duration::days(3)),
            vec!["relance".to_string()]
        );
    }
}
