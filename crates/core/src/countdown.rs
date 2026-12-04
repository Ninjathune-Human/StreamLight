use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, PartialEq)]
pub struct Countdown {
    pub target: SystemTime,
}

impl Countdown {
    /// Temps restant avant la cible ; zéro si elle est passée.
    pub fn remaining(&self, now: SystemTime) -> Duration {
        self.target.duration_since(now).unwrap_or(Duration::ZERO)
    }

    /// `MM:SS`, ou `HH:MM:SS` à partir d'une heure. Les fractions de seconde
    /// sont arrondies au-dessus pour ne jamais afficher 00:00 avant la fin.
    pub fn display(&self, now: SystemTime) -> String {
        let rem = self.remaining(now);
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
