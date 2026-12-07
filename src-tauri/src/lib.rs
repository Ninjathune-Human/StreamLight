//! Enveloppe Tauri de StreamLight : une fenêtre qui affiche `ui/dist/main`, et des commandes qui
//! délèguent à `studio-app`. Aucune logique métier ici.

mod commands;
mod engine;

pub use commands::{install, preview_window_event, PREVIEW_LABEL};
pub use engine::{make_engine, DEV_NOTICE};

/// Événement émis vers l'interface quand la fermeture est demandée pendant le direct.
pub const CLOSE_REQUESTED_EVENT: &str = "fermeture-demandee";

pub fn run() {
    use std::sync::Arc;

    use tauri::Emitter;
    use studio_app::{production_core, AppHost, CoreFactory};
    use studio_core::config::Config;

    let Some(config_path) = Config::default_path() else {
        eprintln!("Aucun dossier de configuration sur ce système : impossible de démarrer.");
        std::process::exit(1);
    };
    let factory: CoreFactory = Box::new(|config| production_core(config, make_engine()?));
    let host = Arc::new(AppHost::new(config_path, factory, DEV_NOTICE.map(str::to_string)));

    let startup = host.clone();
    let closing = host.clone();
    let previewing = host.clone();
    install(tauri::Builder::default(), host)
        .on_window_event(move |window, event| {
            preview_window_event(window, event, &previewing);
            // La fenêtre d'aperçu se ferme librement, même pendant le direct : seule la principale demande confirmation.
            if window.label() != "main" {
                return;
            }
            // Fermer la fenêtre pendant le direct couperait le flux sans prévenir : on garde la fenêtre et
            // on demande à l'interface de confirmer (elle appelle ensuite `quit_after_stop`).
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if closing.is_streaming() {
                    api.prevent_close();
                    let _ = window.emit(CLOSE_REQUESTED_EVENT, ());
                }
            }
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(move |_app| {
            // Spectateurs et tchat de l'iPad : démarrés en arrière-plan, la fenêtre ne les attend pas.
            let host = startup.clone();
            tauri::async_runtime::spawn(async move { host.activate().await });
            // Recherche de mise à jour : une minute après le démarrage, puis toutes les 24 h (silence sans réseau).
            let updater = startup.updater();
            tauri::async_runtime::spawn(updater.run_schedule(std::time::Duration::from_secs(60), std::time::Duration::from_secs(24 * 3600)));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de StreamLight");
}
