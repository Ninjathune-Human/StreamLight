//! Commandes de l'enchainement des compositions du theme Faisceau (`get_theme_chain`, `set_theme_chain`), des appels
//! directs a `AppHost`. Elles sont ici et non dans `commands.rs` : leur gestionnaire est ajoute a celui des autres
//! commandes par `commands::handlers`, qui n'appelle `invoke_handler` qu'une fois.

use std::sync::Arc;

use studio_app::{AppHost, CommandError, ThemeChainDto};
use tauri::ipc::Invoke;
use tauri::State;

/// Noms des commandes de ce module (pour aiguiller un appel vers `handler`).
const NOMS: [&str; 2] = ["get_theme_chain", "set_theme_chain"];

/// Vrai si la commande appartient a ce module.
pub fn est_theme(nom: &str) -> bool {
    NOMS.contains(&nom)
}

#[tauri::command]
async fn get_theme_chain(host: State<'_, Arc<AppHost>>) -> Result<ThemeChainDto, CommandError> {
    host.inner().get_theme_chain()
}

#[tauri::command]
async fn set_theme_chain(host: State<'_, Arc<AppHost>>, chain: String) -> Result<(), CommandError> {
    host.inner().set_theme_chain(&chain)
}

/// Fixe le type d'un gestionnaire de commandes (le parametre de la fermeture est alors deduit).
pub fn typer<R, F>(f: F) -> F
where
    R: tauri::Runtime,
    F: Fn(Invoke<R>) -> bool + Send + Sync + 'static,
{
    f
}

/// Gestionnaire des deux commandes de ce module.
pub fn handler<R: tauri::Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    typer::<R, _>(tauri::generate_handler![get_theme_chain, set_theme_chain])
}
