//! Commande de la sortie vidéo ajoutee apres coup (`set_encoding`), un appel direct a `AppHost`. Elle est ici et non
//! dans `commands.rs` : son gestionnaire est ajoute a celui des autres commandes par `commands::handlers`, qui
//! n'appelle `invoke_handler` qu'une fois.

use std::sync::Arc;

use studio_app::{AppHost, CommandError};
use tauri::ipc::Invoke;
use tauri::State;

/// Noms des commandes de ce module (pour aiguiller un appel vers `handler`).
const NOMS: [&str; 1] = ["set_encoding"];

/// Vrai si la commande appartient a ce module.
pub fn est_sortie(nom: &str) -> bool {
    NOMS.contains(&nom)
}

/// Choisit l'encodage du prochain direct : « qualite », « p4 » ou « p3 ».
#[tauri::command]
async fn set_encoding(host: State<'_, Arc<AppHost>>, encoding: String) -> Result<(), CommandError> {
    host.inner().set_encoding(&encoding)
}

/// Gestionnaire de la commande de ce module.
pub fn handler<R: tauri::Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    crate::commands_theme::typer::<R, _>(tauri::generate_handler![set_encoding])
}
