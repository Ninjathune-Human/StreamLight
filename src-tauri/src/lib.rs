//! Enveloppe Tauri de StreamLight : une fenêtre qui affiche `ui/dist/main`, et des commandes qui
//! délèguent à `studio-app`. Aucune logique métier ici.

mod commands;
mod commands_raccourcis;
mod commands_sortie;
mod commands_text;
mod commands_theme;
mod engine;
mod global_shortcuts;

pub use commands::{handlers, install, preview_window_event, PREVIEW_LABEL};
pub use engine::{make_engine, DEV_NOTICE};

/// Événement émis vers l'interface quand la fermeture est demandée pendant le direct.
pub const CLOSE_REQUESTED_EVENT: &str = "fermeture-demandee";

/// Événement émis vers l'interface quand une adresse `streamlight://scene/<id>` arrive (touche du Stream Deck) :
/// l'interface demande alors la scène par `take_scene_request`.
pub const SCENE_REQUEST_EVENT: &str = "scene-demandee";

/// Événement émis vers l'interface quand l'adresse `streamlight://tchat` arrive (touche du tchat du Stream Deck) :
/// l'interface fait ce que fait l'interrupteur de la ligne Tchat. Rien n'est retenu : au lancement, il n'y a pas d'événement.
pub const TCHAT_REQUEST_EVENT: &str = "tchat-demande";

pub fn run() {
    use std::sync::Arc;

    use tauri::{Emitter, Manager};
    use tauri_plugin_deep_link::DeepLinkExt;
    use studio_app::{production_core_with, AppHost, CoreFactory};
    use studio_core::config::Config;

    let Some(config_path) = Config::default_path() else {
        eprintln!("Aucun dossier de configuration sur ce système : impossible de démarrer.");
        std::process::exit(1);
    };
    // L'`AppHost` démarre libobs : il n'est construit que dans `setup`, après les plugins. Un second lancement (touche
    // du Stream Deck) se termine pendant l'initialisation de l'instance unique, avant d'avoir rien démarré.
    commands::handlers(tauri::Builder::default())
        .on_window_event(|window, event| {
            // Avant `setup`, l'état n'existe pas encore : aucun événement à traiter.
            let Some(host) = window.try_state::<Arc<AppHost>>() else { return };
            let host = host.inner();
            preview_window_event(window, event, host);
            // La fenêtre d'aperçu se ferme librement, même pendant le direct : seule la principale demande confirmation.
            if window.label() != "main" {
                return;
            }
            // Fermer la fenêtre pendant le direct couperait le flux sans prévenir : on garde la fenêtre et
            // on demande à l'interface de confirmer (elle appelle ensuite `quit_after_stop`).
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if host.is_streaming() {
                    api.prevent_close();
                    let _ = window.emit(CLOSE_REQUESTED_EVENT, ());
                }
            }
        })
        // Instance unique : doit être le premier plugin. Un second lancement (touche du Stream Deck, adresse en
        // argument) transmet ses arguments à l'instance ouverte et se termine sans fenêtre. Sans adresse de scène
        // (relancement `/R` de l'installateur, double clic), il ne se passe rien d'autre : la fenêtre n'est pas
        // amenée au premier plan, pour ne pas voler le focus au jeu pendant un direct.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let Some(host) = app.try_state::<Arc<AppHost>>() else { return };
            if host.scene_url_received(&argv) {
                let _ = app.emit(SCENE_REQUEST_EVENT, ());
            }
            if host.chat_url_received(&argv) {
                let _ = app.emit(TCHAT_REQUEST_EVENT, ());
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        // Raccourcis clavier globaux des scènes : enregistrés par `PluginShortcuts` (les appuis suivent le chemin d'une adresse de scène).
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_drag::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            let factory: CoreFactory = Box::new(move |config| {
                let registrar: Arc<dyn studio_app::global_shortcuts::GlobalShortcuts> = Arc::new(global_shortcuts::PluginShortcuts::new(handle.clone()));
                production_core_with(config, make_engine()?, Some(registrar))
            });
            let host = Arc::new(AppHost::new(config_path, factory, DEV_NOTICE.map(str::to_string)));
            // Application fermée : la touche du Stream Deck la lance avec l'adresse en argument ; la scène est
            // montrée dès que l'interface la demande (`take_scene_request`).
            host.scene_url_received(&std::env::args().collect::<Vec<_>>());
            app.manage(host.clone());
            // Le schéma `streamlight://` est inscrit à l'installation (configuration `deep-link`) ; on le réinscrit
            // à chaque lancement pour qu'il pointe toujours sur l'exécutable en cours (échec : ligne au journal).
            if let Err(e) = app.deep_link().register(studio_app::shortcuts::SCHEME) {
                studio_engine::diag::warn(&format!("raccourcis : schéma {}:// non inscrit ({e})", studio_app::shortcuts::SCHEME));
            }
            // Spectateurs et tchat de l'iPad : démarrés en arrière-plan, la fenêtre ne les attend pas.
            let activating = host.clone();
            tauri::async_runtime::spawn(async move { activating.activate().await });
            // Recherche de mise à jour : une minute après le démarrage, puis toutes les 24 h (silence sans réseau).
            let updater = host.updater();
            tauri::async_runtime::spawn(updater.run_schedule(std::time::Duration::from_secs(60), std::time::Duration::from_secs(24 * 3600)));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de StreamLight");
}
