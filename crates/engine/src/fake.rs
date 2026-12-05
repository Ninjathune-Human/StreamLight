use studio_core::scene::{ItemKind, Scene};

use crate::{clamp_volume, AudioChannel, EngineError, EngineStats, StreamConfig, StreamEngine};

/// Moteur factice pour les tests : aucun flux réel, état simplement enregistré.
#[derive(Debug)]
pub struct FakeEngine {
    webcam_present: bool,
    scene: Option<String>,
    streaming: bool,
    mic: f32,
    desktop: f32,
    ticks: u32,
    last_tick: Option<std::time::SystemTime>,
    issues: Vec<String>,
    webcam_choice: Option<String>,
}

/// Valeurs factices renvoyées pendant une diffusion simulée (aucune mesure réelle).
const FAKE_STATS: EngineStats = EngineStats {
    bitrate_kbps: 6000,
    dropped_frames: 0,
    fps: Some(60.0),
    cpu_pct: Some(12.5),
    gpu_pct: Some(20.0),
};

impl FakeEngine {
    /// Moteur avec webcam disponible.
    pub fn new() -> Self {
        Self { webcam_present: true, scene: None, streaming: false, mic: 1.0, desktop: 1.0, ticks: 0, last_tick: None, issues: Vec::new(), webcam_choice: None }
    }

    /// Moteur dont la scène à l'antenne signale ces problèmes de sources.
    pub fn with_issues(issues: Vec<String>) -> Self {
        Self { issues, ..Self::new() }
    }

    /// Moteur sans webcam : les scènes qui en contiennent une échouent.
    pub fn without_webcam() -> Self {
        Self { webcam_present: false, ..Self::new() }
    }

    /// Nom de la dernière scène appliquée avec succès.
    pub fn applied_scene(&self) -> Option<&str> {
        self.scene.as_deref()
    }

    pub fn is_streaming(&self) -> bool {
        self.streaming
    }

    /// Dernière caméra choisie par nom.
    pub fn chosen_webcam(&self) -> Option<&str> {
        self.webcam_choice.as_deref()
    }

    /// Nombre d'appels à `tick_countdowns`.
    pub fn countdown_ticks(&self) -> u32 {
        self.ticks
    }

    /// Instant du dernier `tick_countdowns`.
    pub fn last_countdown_tick(&self) -> Option<std::time::SystemTime> {
        self.last_tick
    }
}

impl Default for FakeEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamEngine for FakeEngine {
    fn apply_scene(&mut self, s: &Scene) -> Result<(), EngineError> {
        let needs_webcam = s.items.iter().any(|i| matches!(i.kind, ItemKind::Webcam));
        if needs_webcam && !self.webcam_present {
            return Err(EngineError::WebcamMissing);
        }
        self.scene = Some(s.name.clone());
        Ok(())
    }

    fn start_stream(&mut self, cfg: StreamConfig) -> Result<(), EngineError> {
        if self.streaming {
            return Err(EngineError::AlreadyStreaming);
        }
        cfg.validate()?;
        self.streaming = true;
        Ok(())
    }

    fn stop_stream(&mut self) {
        self.streaming = false;
    }

    fn set_volume(&mut self, ch: AudioChannel, v: f32) {
        let v = clamp_volume(v);
        match ch {
            AudioChannel::Mic => self.mic = v,
            AudioChannel::Desktop => self.desktop = v,
        }
    }

    fn volume(&self, ch: AudioChannel) -> f32 {
        match ch {
            AudioChannel::Mic => self.mic,
            AudioChannel::Desktop => self.desktop,
        }
    }

    fn webcam_present(&self) -> bool {
        self.webcam_present
    }

    fn webcam_devices(&self) -> Vec<String> {
        vec!["Elgato Facecam".to_string(), "Facecam corrigée (Caméra virtuelle Windows)".to_string()]
    }

    fn set_webcam_device(&mut self, name: Option<String>) -> Result<(), EngineError> {
        self.webcam_choice = name;
        Ok(())
    }

    fn preview(&mut self, item: usize, _reset: bool) -> crate::PreviewOutcome {
        // Image factice : un petit aplat bleu, pour les tests de la chaîne complète.
        let px: Vec<u8> = (0..16 * 9).flat_map(|_| [200u8, 120, 40, 255]).collect();
        match crate::preview::encode_bgra_jpeg(&px, 16, 9, crate::preview::PREVIEW_JPEG_QUALITY) {
            Some(jpeg) => crate::PreviewOutcome::Frame { item, jpeg },
            None => crate::PreviewOutcome::Waiting,
        }
    }

    fn source_issues(&self) -> Vec<String> {
        self.issues.clone()
    }

    fn tick_countdowns(&mut self, now: std::time::SystemTime) {
        self.ticks += 1;
        self.last_tick = Some(now);
    }

    fn stats(&self) -> EngineStats {
        if self.streaming {
            FAKE_STATS
        } else {
            EngineStats::default()
        }
    }
}
