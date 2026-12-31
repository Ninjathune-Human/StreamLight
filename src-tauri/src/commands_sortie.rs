//! Commandes de la sortie vidéo ajoutees apres coup (encodage, écran capté), des appels directs a `AppHost`. Elles sont
//! ici et non dans `commands.rs` : leur gestionnaire est ajoute a celui des autres commandes par `commands::handlers`, qui
//! n'appelle `invoke_handler` qu'une fois.

use std::sync::Arc;

use studio_app::dto::ScreensDto;
use studio_app::{AppHost, CommandError};
use tauri::ipc::Invoke;
use tauri::State;

/// Noms des commandes de ce module (pour aiguiller un appel vers `handler`).
const NOMS: [&str; 3] = ["set_encoding", "list_screens", "set_screen"];

/// Vrai si la commande appartient a ce module.
pub fn est_sortie(nom: &str) -> bool {
    NOMS.contains(&nom)
}

/// Choisit l'encodage du prochain direct : « qualite », « p4 » ou « p3 ».
#[tauri::command]
async fn set_encoding(host: State<'_, Arc<AppHost>>, encoding: String) -> Result<(), CommandError> {
    host.inner().set_encoding(&encoding)
}

/// Écrans allumés et écran choisi pour la capture.
#[tauri::command]
async fn list_screens(host: State<'_, Arc<AppHost>>) -> Result<ScreensDto, CommandError> {
    host.inner().list_screens()
}

/// Choisit l'écran capté (`null` : écran principal).
#[tauri::command]
async fn set_screen(host: State<'_, Arc<AppHost>>, id: Option<String>) -> Result<(), CommandError> {
    host.inner().set_screen(id)
}

/// Gestionnaire des commandes de ce module.
pub fn handler<R: tauri::Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    crate::commands_theme::typer::<R, _>(tauri::generate_handler![set_encoding, list_screens, set_screen])
}
