//! Logique métier partagée par l'API et l'application desktop.
//!
//! Rien ici ne dépend du réseau ni de la base : le même code tourne côté
//! serveur et, plus tard, dans le cache hors ligne de l'app Tauri.

pub mod forms;
pub mod paperwork;
pub mod process;
pub mod templates;
pub mod moodboard;
pub mod brandhub;
pub mod calendar;
pub mod finance;
pub mod library;
pub mod pdf_metrics;
pub mod pdf;
pub mod docs_pdf;
pub mod stripe;
pub mod artifacts;
pub mod canvas;
