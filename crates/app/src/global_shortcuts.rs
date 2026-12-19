//! Raccourcis clavier globaux des scènes : ce que le coeur attend de l'enregistreur (l'enveloppe Tauri en donne un
//! réel, les tests un faux). Rien ici ne dépend de Tauri ni de Windows.

use studio_core::shortcut::Registration;

/// Enregistreur de raccourcis globaux du système.
pub trait GlobalShortcuts: Send + Sync {
    /// Retire tous les raccourcis de l'application puis enregistre ceux-ci. Rend les identifiants des scènes dont la
    /// combinaison a été refusée par le système (déjà prise par une autre application) : cela ne bloque rien.
    fn replace_all(&self, entries: &[Registration]) -> Vec<String>;
}
