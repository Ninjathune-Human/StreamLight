//! Enveloppe Tauri d'OBS léger : une fenêtre qui affiche `ui/dist/main`, et des commandes qui
//! délèguent à `studio-app`. Aucune logique métier ici.

mod commands;
mod engine;

pub use commands::install;
pub use engine::{make_engine, DEV_NOTICE};

pub fn run() {
    use std::sync::Arc;

    use studio_app::{production_core, AppHost, CoreFactory};
    use studio_core::config::Config;

    let Some(config_path) = Config::default_path() else {
        eprintln!("Aucun dossier de configuration sur ce système : impossible de démarrer.");
        std::process::exit(1);
    };
    let factory: CoreFactory = Box::new(|config| production_core(config, make_engine()?));
    let host = Arc::new(AppHost::new(config_path, factory, DEV_NOTICE.map(str::to_string)));

    let startup = host.clone();
    install(tauri::Builder::default(), host)
        .plugin(tauri_plugin_opener::init())
        .setup(move |_app| {
            // Spectateurs et tchat de l'iPad : démarrés en arrière-plan, la fenêtre ne les attend pas.
            let host = startup.clone();
            tauri::async_runtime::spawn(async move { host.activate().await });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement d'OBS léger");
}
