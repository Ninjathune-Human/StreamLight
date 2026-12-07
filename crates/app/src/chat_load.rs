//! Détection du jeu, sans appel système à risque : le tchat repasse en mode économe dès que le direct prend du retard, et revient
//! au mode animé après 10 s de calme. Signal : la cadence réelle des images de sortie du moteur (sous 90 % de la
//! cadence cible) ou des images réseau perdues en hausse, mesurés toutes les 2 s. Hors direct, rien ne gêne : le
//! mode reste animé. Fonctions pures, sans horloge ni moteur, pour tester sans Windows.

use std::time::{Duration, Instant};

use crate::chat_overlay::ChatMode;

/// Cadence cible de la sortie vidéo.
pub const TARGET_FPS: f64 = 60.0;
/// Sous cette part de la cadence cible, le direct est considéré en retard.
const LAG_RATIO: f64 = 0.9;
/// Calme nécessaire avant de revenir au mode animé.
pub const CALM_BEFORE_ANIMATED: Duration = Duration::from_secs(10);
/// Intervalle de mesure (secondes) : au plus une interrogation du moteur toutes les 2 s.
pub const POLL_EVERY: Duration = Duration::from_secs(2);
/// Intervalle minimal entre deux mesures pour en tirer une cadence.
const MIN_INTERVAL: Duration = Duration::from_millis(500);

/// Ce que le moteur dit de la charge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Signals {
    pub streaming: bool,
    /// Images de sortie par seconde depuis la mesure précédente ; `None` si inconnue.
    pub output_fps: Option<f64>,
    /// Images réseau perdues depuis la mesure précédente.
    pub dropped_delta: u64,
}

impl Signals {
    fn strained(&self) -> bool {
        self.streaming && (self.dropped_delta > 0 || self.output_fps.is_some_and(|f| f < TARGET_FPS * LAG_RATIO))
    }
}

/// Mode du tchat d'après les signaux, avec hystérésis : passage immédiat à l'économe, retour à l'animé après
/// `CALM_BEFORE_ANIMATED` de calme continu.
pub struct GameDetector {
    mode: ChatMode,
    calm_since: Option<Instant>,
}

impl GameDetector {
    pub fn new() -> Self {
        Self { mode: ChatMode::Animated, calm_since: None }
    }

    pub fn mode(&self) -> ChatMode {
        self.mode
    }

    pub fn update(&mut self, signals: &Signals, now: Instant) -> ChatMode {
        if signals.strained() {
            self.mode = ChatMode::Economy;
            self.calm_since = None;
        } else if self.mode == ChatMode::Economy {
            let since = *self.calm_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= CALM_BEFORE_ANIMATED {
                self.mode = ChatMode::Animated;
                self.calm_since = None;
            }
        }
        self.mode
    }
}

impl Default for GameDetector {
    fn default() -> Self {
        Self::new()
    }
}

/// Transforme les compteurs du moteur (images de sortie, images réseau perdues) en signaux.
pub struct LoadSampler {
    last: Option<(Instant, u64, u64)>,
}

impl LoadSampler {
    pub fn new() -> Self {
        Self { last: None }
    }

    /// `reading` : `Some((images de sortie, images perdues))` pendant un direct, `None` sinon.
    pub fn sample(&mut self, now: Instant, reading: Option<(u64, u64)>) -> Signals {
        let Some((frames, dropped)) = reading else {
            self.last = None;
            return Signals { streaming: false, output_fps: None, dropped_delta: 0 };
        };
        let unknown = Signals { streaming: true, output_fps: None, dropped_delta: 0 };
        let Some((t, f0, d0)) = self.last else {
            self.last = Some((now, frames, dropped));
            return unknown;
        };
        if frames < f0 || dropped < d0 {
            // Nouveau direct : les compteurs repartent de zéro.
            self.last = Some((now, frames, dropped));
            return unknown;
        }
        let dt = now.saturating_duration_since(t);
        if dt < MIN_INTERVAL {
            return unknown;
        }
        self.last = Some((now, frames, dropped));
        Signals { streaming: true, output_fps: Some((frames - f0) as f64 / dt.as_secs_f64()), dropped_delta: dropped - d0 }
    }
}

impl Default for LoadSampler {
    fn default() -> Self {
        Self::new()
    }
}
