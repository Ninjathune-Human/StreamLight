//! Commandes des textes dessinés par le moteur de StreamLight (`render_text`, `list_fonts`), des appels directs à
//! `AppCore`. Elles sont ici et non dans `commands.rs` : leur gestionnaire est ajouté à celui des autres commandes par
//! `commands::handlers`, qui n'appelle `invoke_handler` qu'une fois.

use std::sync::Arc;

use studio_app::{AppHost, CommandError, TextPreviewDto, TextPreviewRequest};
use tauri::ipc::Invoke;
use tauri::State;

/// Noms des commandes de ce module (pour aiguiller un appel vers `handler`).
const NOMS: [&str; 2] = ["render_text", "list_fonts"];

/// Vrai si la commande appartient à ce module.
pub fn est_texte(nom: &str) -> bool {
    NOMS.contains(&nom)
}

#[tauri::command]
async fn render_text(host: State<'_, Arc<AppHost>>, request: TextPreviewRequest) -> Result<TextPreviewDto, CommandError> {
    host.core()?.render_text(request)
}

#[tauri::command]
async fn list_fonts(host: State<'_, Arc<AppHost>>) -> Result<Vec<String>, CommandError> {
    Ok(host.core()?.list_fonts())
}

/// Gestionnaire des deux commandes de ce module.
pub fn handler<R: tauri::Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    crate::commands_theme::typer::<R, _>(tauri::generate_handler![render_text, list_fonts])
}
