//! Erreur des commandes : un code stable et un message français sans secret, que l'interface peut
//! afficher tel quel.

use std::fmt;

use serde::Serialize;

/// Erreur renvoyée à l'interface. Sérialisée en `{"code": "...", "message": "..."}`.
///
/// Le message est court, en français, et ne contient jamais de jeton, de clé de diffusion ni de
/// corps de réponse HTTP brut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl CommandError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.to_string(), message: message.into() }
    }

    /// La scène demandée contient une webcam alors qu'aucune n'est branchée.
    pub fn webcam_absente() -> Self {
        Self::new(
            "webcam_absente",
            "Aucune webcam n'est disponible : branchez la caméra ou choisissez une scène sans webcam.",
        )
    }

    pub fn non_connecte() -> Self {
        Self::new("non_connecte", "Connexion à Twitch nécessaire : connectez-vous d'abord.")
    }

    pub fn reseau() -> Self {
        Self::new("reseau", "Impossible de joindre Twitch : vérifiez la connexion Internet.")
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CommandError {}
