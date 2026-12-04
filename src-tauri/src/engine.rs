//! Choix du moteur de diffusion selon la plateforme.
//!
//! Windows : libobs (`ObsEngine`). Ailleurs : `FakeEngine`, une version de développement qui ne
//! diffuse rien ; l'interface le dit par un avertissement permanent (`get_status.warning`).

use studio_app::CommandError;
use studio_engine::StreamEngine;

/// Avertissement permanent des versions sans moteur réel.
#[cfg(not(windows))]
pub const DEV_NOTICE: Option<&str> =
    Some("Version de développement : le moteur est simulé, rien n'est diffusé.");
#[cfg(windows)]
pub const DEV_NOTICE: Option<&str> = None;

#[cfg(windows)]
pub fn make_engine() -> Result<Box<dyn StreamEngine + Send>, CommandError> {
    studio_engine::ObsEngine::new()
        .map(|e| Box::new(e) as Box<dyn StreamEngine + Send>)
        .map_err(|e| CommandError::new("moteur", format!("Le moteur de diffusion n'a pas démarré : {e}")))
}

#[cfg(not(windows))]
pub fn make_engine() -> Result<Box<dyn StreamEngine + Send>, CommandError> {
    Ok(Box::new(studio_engine::FakeEngine::new()))
}
