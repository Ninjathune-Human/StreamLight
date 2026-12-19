//! Raccourcis clavier globaux des scènes : ce que le coeur attend de l'enregistreur (l'enveloppe Tauri en donne un
//! réel, les tests un faux) et la garde qui ignore les répétitions d'une touche maintenue. Rien ici ne dépend de
//! Tauri ni de Windows.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use studio_core::shortcut::Registration;

/// Enregistreur de raccourcis globaux du système.
pub trait GlobalShortcuts: Send + Sync {
    /// Retire tous les raccourcis de l'application puis enregistre ceux-ci. Rend les identifiants des scènes dont la
    /// combinaison a été refusée par le système (déjà prise par une autre application) : cela ne bloque rien.
    fn replace_all(&self, entries: &[Registration]) -> Vec<String>;
}

/// Ignore les répétitions d'un raccourci maintenu : seul le premier appui demande la scène. Le relâchement libère
/// la scène ; sans relâchement reçu, la garde cède d'elle-même après `hold` sans aucun événement de cette scène.
pub struct PressGuard {
    hold: Duration,
    last_seen: HashMap<String, Instant>,
}

impl PressGuard {
    pub fn new(hold: Duration) -> Self {
        Self { hold, last_seen: HashMap::new() }
    }

    /// Vrai si l'événement doit demander la scène (un appui qui n'est pas la répétition d'un appui maintenu).
    pub fn event(&mut self, scene_id: &str, pressed: bool, now: Instant) -> bool {
        if !pressed {
            self.last_seen.remove(scene_id);
            return false;
        }
        let held = self.last_seen.get(scene_id).is_some_and(|t| now.saturating_duration_since(*t) < self.hold);
        self.last_seen.insert(scene_id.to_string(), now);
        !held
    }
}
