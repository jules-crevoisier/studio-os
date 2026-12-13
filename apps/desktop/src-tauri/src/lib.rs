//! Studio OS pour PC : une fenêtre native sur l'instance Studio OS du studio.
//!
//! Au premier lancement, un écran local demande l'adresse du serveur. Elle est
//! gardée dans le dossier de configuration de l'app, puis la fenêtre charge
//! l'application web de ce serveur : connexion par code, cookies et données
//! restent ceux du serveur. Le site distant n'a accès à aucune commande
//! native (aucune capacité « remote ») ; les liens vers d'autres sites
//! s'ouvrent dans le navigateur par défaut.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Manager, WebviewUrl, WebviewWindowBuilder,
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
};
use tauri_plugin_opener::OpenerExt;
use url::Url;

const MAIN: &str = "main";

#[derive(Default, Serialize, Deserialize)]
struct Config {
    server: Option<String>,
}

/// Origine du serveur en cours, partagée avec le filtre de navigation.
#[derive(Default, Clone)]
struct Server(Arc<Mutex<Option<Url>>>);

fn config_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("config.json"))
}

fn load_config(app: &AppHandle) -> Config {
    config_path(app)
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(app: &AppHandle, c: &Config) -> Result<(), String> {
    let p = config_path(app).ok_or("dossier de configuration introuvable")?;
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(p, serde_json::to_vec_pretty(c).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Adresse saisie → URL du serveur (https par défaut, http seulement en local).
pub fn normalize_server(raw: &str) -> Result<Url, String> {
    let raw = raw.trim().trim_end_matches('/');
    if raw.is_empty() {
        return Err("Indiquez l'adresse de votre Studio OS.".into());
    }
    let with_scheme = if raw.contains("://") { raw.to_string() } else { format!("https://{raw}") };
    let url = Url::parse(&with_scheme).map_err(|_| "Adresse invalide.".to_string())?;
    let host = url.host_str().unwrap_or("").to_string();
    let local = host == "localhost" || host == "127.0.0.1" || host.ends_with(".local");
    match url.scheme() {
        "https" => {}
        "http" if local => {}
        "http" => return Err("Utilisez une adresse https:// (http n'est accepté qu'en local).".into()),
        _ => return Err("Adresse invalide.".into()),
    }
    if host.is_empty() || !url.username().is_empty() || url.password().is_some() {
        return Err("Adresse invalide.".into());
    }
    let mut root = url.clone();
    root.set_path("/");
    root.set_query(None);
    root.set_fragment(None);
    Ok(root)
}

fn same_origin(a: &Url, b: &Url) -> bool {
    a.scheme() == b.scheme() && a.host_str() == b.host_str() && a.port_or_known_default() == b.port_or_known_default()
}

/// Pages locales de l'app (écran de connexion).
fn is_local(url: &Url) -> bool {
    url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost")
}

/// (Re)crée la fenêtre principale sur le serveur, ou sur l'écran de connexion.
fn open_main(app: &AppHandle, server: Option<Url>) -> tauri::Result<()> {
    let state = app.state::<Server>().inner().clone();
    *state.0.lock().expect("verrou") = server.clone();
    if let Some(w) = app.get_webview_window(MAIN) {
        w.destroy()?;
    }
    let target = match &server {
        Some(u) => WebviewUrl::External(u.clone()),
        None => WebviewUrl::App("index.html".into()),
    };
    let handle = app.clone();
    WebviewWindowBuilder::new(app, MAIN, target)
        .title("Studio OS")
        .inner_size(1360.0, 860.0)
        .min_inner_size(960.0, 600.0)
        .on_navigation(move |url| {
            let current = state.0.lock().expect("verrou").clone();
            if is_local(url) || current.as_ref().is_some_and(|s| same_origin(s, url)) {
                return true;
            }
            if matches!(url.scheme(), "http" | "https" | "mailto") {
                let _ = handle.opener().open_url(url.as_str(), None::<&str>);
            }
            false
        })
        .build()?;
    Ok(())
}

#[tauri::command]
fn current_server(app: AppHandle) -> Option<String> {
    load_config(&app).server
}

/// Écran de connexion : vérifie l'adresse, la mémorise et ouvre le serveur.
#[tauri::command]
fn connect(app: AppHandle, address: String) -> Result<(), String> {
    let url = normalize_server(&address)?;
    save_config(&app, &Config { server: Some(url.to_string()) })?;
    let handle = app.clone();
    // La fenêtre appelante est détruite : on la recrée hors de la commande.
    app.run_on_main_thread(move || {
        let _ = open_main(&handle, Some(url));
    })
    .map_err(|e| e.to_string())
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let change = MenuItem::with_id(app, "server", "Changer de serveur…", true, Some("CmdOrCtrl+Shift+K"))?;
    let reload = MenuItem::with_id(app, "reload", "Recharger", true, Some("CmdOrCtrl+R"))?;
    let browser = MenuItem::with_id(app, "browser", "Ouvrir dans le navigateur", true, None::<&str>)?;
    let file = Submenu::with_items(
        app,
        "Studio OS",
        true,
        &[&change, &reload, &browser, &PredefinedMenuItem::separator(app)?, &PredefinedMenuItem::quit(app, Some("Quitter"))?],
    )?;
    let edit = Submenu::with_items(
        app,
        "Édition",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("Annuler"))?,
            &PredefinedMenuItem::redo(app, Some("Rétablir"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some("Couper"))?,
            &PredefinedMenuItem::copy(app, Some("Copier"))?,
            &PredefinedMenuItem::paste(app, Some("Coller"))?,
            &PredefinedMenuItem::select_all(app, Some("Tout sélectionner"))?,
        ],
    )?;
    Menu::with_items(app, &[&file, &edit])
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window(MAIN) {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
        .manage(Server::default())
        .invoke_handler(tauri::generate_handler![connect, current_server])
        .setup(|app| {
            let handle = app.handle().clone();
            app.set_menu(menu(&handle)?)?;
            app.on_menu_event(|app, event| match event.id().as_ref() {
                "server" => {
                    let _ = open_main(app, None);
                }
                "reload" => {
                    if let Some(w) = app.get_webview_window(MAIN) {
                        let _ = w.eval("location.reload()");
                    }
                }
                "browser" => {
                    if let Some(s) = app.state::<Server>().0.lock().expect("verrou").clone() {
                        let _ = app.opener().open_url(s.as_str(), None::<&str>);
                    }
                }
                _ => {}
            });
            let server = load_config(&handle).server.and_then(|s| normalize_server(&s).ok());
            open_main(&handle, server)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("échec du lancement de Studio OS");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses() {
        assert_eq!(normalize_server("studio.exemple.fr").unwrap().as_str(), "https://studio.exemple.fr/");
        assert_eq!(normalize_server("https://studio.exemple.fr/clients?x=1").unwrap().as_str(), "https://studio.exemple.fr/");
        assert_eq!(normalize_server("http://localhost:5173").unwrap().as_str(), "http://localhost:5173/");
        assert!(normalize_server("http://studio.exemple.fr").is_err());
        assert!(normalize_server("javascript:alert(1)").is_err());
        assert!(normalize_server("https://moi:secret@studio.fr").is_err());
        assert!(normalize_server("  ").is_err());
        let a = Url::parse("https://studio.fr/").unwrap();
        assert!(same_origin(&a, &Url::parse("https://studio.fr/clients/1").unwrap()));
        assert!(!same_origin(&a, &Url::parse("https://figma.com/").unwrap()));
        assert!(!same_origin(&a, &Url::parse("https://studio.fr:8443/").unwrap()));
    }
}
