//! Statistiques affichées dans l'interface : spectateurs, durée de diffusion, mesures du moteur.

use std::time::SystemTime;

use crate::EngineStats;

/// Instantané des statistiques. `viewers` vaut `None` quand le nombre est inconnu (hors ligne,
/// erreur réseau), ce qui est distinct de `Some(0)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatsSnapshot {
    pub viewers: Option<u32>,
    pub uptime_secs: u64,
    pub engine: EngineStats,
}

/// Compose un instantané. La durée est en secondes entières (tronquée) ; elle vaut 0 hors
/// diffusion ou si l'horloge a reculé (`started_at` postérieur à `now`).
pub fn snapshot(
    engine: EngineStats,
    viewers: Option<u32>,
    started_at: Option<SystemTime>,
    now: SystemTime,
) -> StatsSnapshot {
    let uptime_secs = started_at
        .and_then(|start| now.duration_since(start).ok())
        .map_or(0, |d| d.as_secs());
    StatsSnapshot { viewers, uptime_secs, engine }
}
