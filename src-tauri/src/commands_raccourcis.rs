//! Commandes des raccourcis clavier globaux des scènes (`get_scene_shortcut_refusals`, `set_scene_shortcuts_suspended`),
//! des appels directs a `AppHost`. Elles sont ici et non dans `commands.rs` : leur gestionnaire est ajoute a celui des
//! autres commandes par `commands::handlers`, qui n'appelle `invoke_handler` qu'une fois.

use std::sync::Arc;

use studio_app::{AppHost, CommandError};
use tauri::ipc::Invoke;
use tauri::State;

/// Noms des commandes de ce module (pour aiguiller un appel vers `handler`).
const NOMS: [&str; 2] = ["get_scene_shortcut_refusals", "set_scene_shortcuts_suspended"];

/// Vrai si la commande appartient a ce module.
pub fn est_raccourcis(nom: &str) -> bool {
    NOMS.contains(&nom)
}

/// Les scenes dont le raccourci est refuse par le systeme (deja pris par une autre application).
#[tauri::command]
async fn get_scene_shortcut_refusals(host: State<'_, Arc<AppHost>>) -> Result<Vec<String>, CommandError> {
    host.inner().shortcut_refusals()
}

/// Suspend les raccourcis globaux pendant la saisie d'un raccourci, ou les retablit.
#[tauri::command]
async fn set_scene_shortcuts_suspended(host: State<'_, Arc<AppHost>>, suspended: bool) -> Result<(), CommandError> {
    host.inner().set_shortcuts_suspended(suspended)
}

/// Gestionnaire des deux commandes de ce module.
pub fn handler<R: tauri::Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    crate::commands_theme::typer::<R, _>(tauri::generate_handler![get_scene_shortcut_refusals, set_scene_shortcuts_suspended])
}
