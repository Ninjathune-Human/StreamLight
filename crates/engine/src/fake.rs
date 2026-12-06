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
    native: Option<(isize, u32, u32)>,
    mic_choice: Option<String>,
    muted: [bool; 2],
    camera: crate::camera::CameraDevice,
    shared: crate::camera::SharedCamera,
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
        Self { webcam_present: true, scene: None, streaming: false, mic: 1.0, desktop: 1.0, ticks: 0, last_tick: None, issues: Vec::new(), webcam_choice: None, native: None, mic_choice: None, muted: [false; 2], camera: Default::default(), shared: Default::default() }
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

    /// Dernier micro choisi par nom.
    pub fn chosen_microphone(&self) -> Option<&str> {
        self.mic_choice.as_deref()
    }

    /// Nombre d'ouvertures de la caméra simulée (1 tant que la source est partagée).
    pub fn camera_opens(&self) -> u32 {
        self.camera.opens()
    }

    /// Affichage natif simulé : (fenêtre, largeur, hauteur).
    pub fn native_preview(&self) -> Option<(isize, u32, u32)> {
        self.native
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
        if needs_webcam {
            // Comme le vrai moteur : une seule source partagée, la caméra n'est ouverte qu'une fois.
            if self.shared.request() == crate::camera::CameraStep::Open {
                if let Err(busy) = self.camera.open(&s.name) {
                    self.shared.failed();
                    return Err(EngineError::Backend(format!("la caméra est déjà ouverte par « {} »", busy.held_by)));
                }
            }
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

    fn native_preview_attach(&mut self, hwnd: isize, width: u32, height: u32) -> Result<(), EngineError> {
        self.native = Some((hwnd, width, height));
        Ok(())
    }

    fn native_preview_resize(&mut self, width: u32, height: u32) -> Result<(), EngineError> {
        if let Some(n) = &mut self.native {
            n.1 = width;
            n.2 = height;
        }
        Ok(())
    }

    fn native_preview_detach(&mut self) {
        self.native = None;
    }

    fn native_preview_active(&self) -> bool {
        self.native.is_some()
    }

    fn microphone_devices(&self) -> Vec<String> {
        vec!["Microphone (Realtek)".to_string(), "Microphone (NVIDIA Broadcast)".to_string()]
    }

    fn set_microphone_device(&mut self, name: Option<String>) -> Result<(), EngineError> {
        self.mic_choice = name;
        Ok(())
    }

    fn set_muted(&mut self, ch: AudioChannel, muted: bool) {
        self.muted[matches!(ch, AudioChannel::Desktop) as usize] = muted;
    }

    fn muted(&self, ch: AudioChannel) -> bool {
        self.muted[matches!(ch, AudioChannel::Desktop) as usize]
    }

    fn levels(&mut self) -> Option<(f32, f32)> {
        let l = |m: bool, v: f32| if m { 0.0 } else { v };
        Some((l(self.muted[0], 0.5), l(self.muted[1], 0.25)))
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
