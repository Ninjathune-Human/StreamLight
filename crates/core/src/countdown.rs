use std::time::{Duration, SystemTime};

use crate::text_style::TextStyle;

/// Durée par défaut d'un compte à rebours : 5 minutes.
pub const DEFAULT_DURATION: Duration = Duration::from_secs(300);
/// Durée maximale : 24 heures.
pub const MAX_DURATION_SECS: u64 = 86_400;

/// Compte à rebours : il enregistre une DURÉE, jamais une échéance. L'instant de départ est un état
/// d'exécution (donné par l'appelant, jamais enregistré) : sans départ, il affiche la durée entière, figée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Countdown {
    pub duration: Duration,
    /// Style du texte (taille, police, couleur...), les mêmes réglages que le calque Texte.
    pub style: TextStyle,
}

impl Countdown {
    pub fn new(duration: Duration) -> Self {
        Self { duration, style: TextStyle::default() }
    }

    /// Temps restant : toute la durée sans départ (ou si l'horloge recule avant le départ), puis décroissant,
    /// zéro à l'échéance et ensuite.
    pub fn remaining(&self, started: Option<SystemTime>, now: SystemTime) -> Duration {
        match started {
            None => self.duration,
            Some(s) => {
                let elapsed = now.duration_since(s).unwrap_or(Duration::ZERO);
                self.duration.saturating_sub(elapsed)
            }
        }
    }

    /// `MM:SS`, ou `HH:MM:SS` à partir d'une heure. Les fractions de seconde
    /// sont arrondies au-dessus pour ne jamais afficher 00:00 avant la fin.
    pub fn display(&self, started: Option<SystemTime>, now: SystemTime) -> String {
        let rem = self.remaining(started, now);
        let mut secs = rem.as_secs();
        if rem.subsec_nanos() > 0 {
            secs += 1;
        }
        let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
        if h > 0 {
            format!("{h:02}:{m:02}:{s:02}")
        } else {
            format!("{m:02}:{s:02}")
        }
    }
}
