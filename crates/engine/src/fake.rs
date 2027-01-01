use std::sync::{Arc, Mutex};

use studio_core::countdown::Countdown;
use studio_core::scene::{ItemKind, Scene, Transform};

use crate::chat_layer::{ChatFrame, ChatLayer};

use crate::{clamp_volume, AudioChannel, Encoding, EngineError, EngineStats, StreamConfig, StreamEngine};

/// Appel de glissement vu par le moteur factice.
#[derive(Debug, Clone, PartialEq)]
pub enum SlideEvent {
    Frames(Vec<studio_core::slide::Frame>),
    Prepare(Vec<studio_core::slide::Frame>),
    Applied(String),
}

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
    screen_choice: Arc<Mutex<Option<crate::select::Screen>>>,
    native: Option<(isize, u32, u32)>,
    native_rect: Option<(i32, i32, u32, u32, bool)>,
    mic_choice: Option<String>,
    voice_choice: Option<String>,
    voice_volume: f32,
    muted: [bool; 4],
    music_volume: f32,
    /// La scène à l'antenne a une musique.
    music_on_air: bool,
    music_dir: Option<std::path::PathBuf>,
    transition_plays: Arc<Mutex<Vec<std::path::PathBuf>>>,
    shader_styles: Arc<Mutex<Vec<String>>>,
    theme_chain: Arc<Mutex<studio_core::shader::Chain>>,
    slide_log: Arc<Mutex<Vec<SlideEvent>>>,
    alert: Arc<Mutex<AlertRecord>>,
    format: Arc<Mutex<studio_core::format::OutputFormat>>,
    video: Arc<Mutex<studio_core::format::VideoOutput>>,
    encoding: Encoding,
    /// Encodage du dernier direct démarré (`None` : aucun).
    started_encoding: Arc<Mutex<Option<Encoding>>>,
    /// Filtre d'image de la webcam : `None` tant qu'aucune valeur non neutre n'est venue, ensuite toujours posé.
    webcam_filter: Arc<Mutex<Option<studio_core::webcam_image::WebcamImage>>>,
    webcam_images: Arc<Mutex<Vec<studio_core::webcam_image::WebcamImage>>>,
    camera: crate::camera::CameraDevice,
    shared: crate::camera::SharedCamera,
    /// Comptes à rebours de la scène à l'antenne, leur instant de départ et le texte affiché au dernier tick.
    countdowns: Vec<Countdown>,
    countdown_start: Option<std::time::SystemTime>,
    texts: Arc<Mutex<Vec<String>>>,
    /// Texte, police et taille de chaque texte de la scène à l'antenne, comme appliqués par le vrai moteur.
    fonts: Arc<Mutex<Vec<crate::AppliedText>>>,
    /// Catalogue des thèmes (couleur de texte du fond).
    themes: Vec<studio_core::theme::Theme>,
    chat_layer: ChatLayer,
    chat: Arc<Mutex<ChatRecord>>,
    chat_emotes: Vec<crate::chat_layer::ChatEmoteSlot>,
    output_frames: Arc<Mutex<Option<(u64, u64)>>>,
}

/// Ce que le moteur factice a reçu pour l'alerte de sub (tests).
#[derive(Debug, Default, Clone)]
pub struct AlertRecord {
    pub layout: Option<(studio_core::alert::Grid, studio_core::alert::GridRect)>,
    /// Vidéos lancées, dans l'ordre.
    pub plays: Vec<std::path::PathBuf>,
    /// Images du pseudo posées (`Some`) ou retirées (`None`), dans l'ordre.
    pub names: Vec<Option<std::path::PathBuf>>,
    /// Le moteur refuse de lancer la vidéo (fichier illisible, aucune scène construite).
    pub refuse: bool,
}

/// Ce que le moteur factice a appliqué pour le tchat à l'antenne (tests).
#[derive(Debug, Default, Clone)]
pub struct ChatRecord {
    /// Chaque image d'animation rendue par `tick_chat`, dans l'ordre.
    pub frames: Vec<ChatFrame>,
    /// Chaque image PNG pointée : chemin, largeur, hauteur.
    pub images: Vec<(std::path::PathBuf, u32, u32)>,
    /// Chaque appel à `set_chat_layer` : affiché, boîte.
    pub layer_calls: Vec<(bool, Transform)>,
    /// Ordre des appels `set_chat_image` ("image") et `set_chat_emotes` ("emotes").
    pub order: Vec<&'static str>,
    /// Chaque appel à `set_chat_emotes`.
    pub emote_calls: Vec<Vec<crate::chat_layer::ChatEmoteSlot>>,
    /// Emotes posées à chaque image d'animation (`tick_chat`), dans le canevas.
    pub placed: Vec<Vec<crate::chat_layer::PlacedEmote>>,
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
        Self { webcam_present: true, scene: None, streaming: false, mic: 1.0, desktop: 1.0, ticks: 0, last_tick: None, issues: Vec::new(), webcam_choice: None, screen_choice: Arc::default(), native: None, native_rect: None, mic_choice: None, voice_choice: None, voice_volume: 1.0, muted: [false; 4], music_volume: 1.0, music_on_air: false, music_dir: None, transition_plays: Arc::new(Mutex::new(Vec::new())), shader_styles: Arc::default(), theme_chain: Arc::default(), slide_log: Arc::default(), alert: Arc::default(), format: Arc::default(), video: Arc::default(), encoding: Encoding::default(), started_encoding: Arc::default(), webcam_filter: Arc::default(), webcam_images: Arc::default(), camera: Default::default(), shared: Default::default(), countdowns: Vec::new(), countdown_start: None, texts: Arc::default(), fonts: Arc::default(), themes: Vec::new(), chat_layer: ChatLayer::new(), chat: Arc::default(), chat_emotes: Vec::new(), output_frames: Arc::default() }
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

    /// Sortie choisie pour le Vocal (`None` : aucune source Vocal).
    pub fn chosen_voice_output(&self) -> Option<&str> {
        self.voice_choice.as_deref()
    }

    /// Nombre d'ouvertures de la caméra simulée (1 tant que la source est partagée).
    pub fn camera_opens(&self) -> u32 {
        self.camera.opens()
    }

    /// Affichage natif simulé : (fenêtre, largeur, hauteur).
    pub fn native_preview(&self) -> Option<(isize, u32, u32)> {
        self.native
    }

    /// Dernier rectangle de l'affichage natif : (x, y, largeur, hauteur, visible).
    pub fn native_placement(&self) -> Option<(i32, i32, u32, u32, bool)> {
        self.native_rect
    }

    /// Écran choisi reçu par le moteur (partagé pour que les tests le lisent après coup).
    pub fn screen_choice_handle(&self) -> Arc<Mutex<Option<crate::select::Screen>>> {
        self.screen_choice.clone()
    }

    /// Dernière caméra choisie par nom.
    pub fn chosen_webcam(&self) -> Option<&str> {
        self.webcam_choice.as_deref()
    }

    /// Textes des comptes à rebours de la scène à l'antenne, tels que dessinés au dernier tick ; le lien reste
    /// valable une fois le moteur confié à l'application (tests).
    pub fn countdown_texts_handle(&self) -> Arc<Mutex<Vec<String>>> {
        self.texts.clone()
    }

    /// Polices et tailles appliquées aux textes de la scène à l'antenne (tests).
    pub fn text_fonts_handle(&self) -> Arc<Mutex<Vec<crate::AppliedText>>> {
        self.fonts.clone()
    }

    /// Compteurs de sortie simulés (tests) : `Some((images, perdues))` pendant un direct simulé.
    pub fn output_frames_handle(&self) -> Arc<Mutex<Option<(u64, u64)>>> {
        self.output_frames.clone()
    }

    /// Encodage avec lequel le dernier direct a démarré : tests.
    pub fn started_encoding_handle(&self) -> Arc<Mutex<Option<Encoding>>> {
        self.started_encoding.clone()
    }

    /// Volets de transition lancés (fichiers vidéo, dans l'ordre) : tests.
    /// Format de sortie reçu par le moteur (partagé pour que les tests le lisent après coup).
    pub fn output_format_handle(&self) -> Arc<Mutex<studio_core::format::OutputFormat>> {
        self.format.clone()
    }

    /// Réglages de la sortie vidéo reçus par le moteur : tests.
    pub fn video_output_handle(&self) -> Arc<Mutex<studio_core::format::VideoOutput>> {
        self.video.clone()
    }

    /// État du filtre d'image posé sur la webcam (voir le champ) et suite des réglages reçus.
    pub fn webcam_filter_handle(&self) -> Arc<Mutex<Option<studio_core::webcam_image::WebcamImage>>> {
        self.webcam_filter.clone()
    }

    pub fn webcam_images_handle(&self) -> Arc<Mutex<Vec<studio_core::webcam_image::WebcamImage>>> {
        self.webcam_images.clone()
    }

    /// Journal de l'alerte de sub : géométrie reçue, vidéos lancées, images du pseudo posées (`Some`) ou retirées (`None`).
    pub fn alert_handle(&self) -> Arc<Mutex<AlertRecord>> {
        self.alert.clone()
    }

    /// Journal des appels de glissement (positions, départs préparés, scènes mises à l'antenne), dans l'ordre.
    pub fn slide_log_handle(&self) -> Arc<Mutex<Vec<SlideEvent>>> {
        self.slide_log.clone()
    }

    /// Styles des transitions shader jouées (leur identifiant), dans l'ordre.
    pub fn shader_styles_handle(&self) -> Arc<Mutex<Vec<String>>> {
        self.shader_styles.clone()
    }

    /// Enchaînement du thème Faisceau reçu du coeur de l'application.
    pub fn theme_chain_handle(&self) -> Arc<Mutex<studio_core::shader::Chain>> {
        self.theme_chain.clone()
    }

    /// Dernier enchaînement reçu (Rubans au départ).
    pub fn theme_chain(&self) -> studio_core::shader::Chain {
        *self.theme_chain.lock().unwrap()
    }

    pub fn transition_plays_handle(&self) -> Arc<Mutex<Vec<std::path::PathBuf>>> {
        self.transition_plays.clone()
    }

    /// Journal du tchat à l'antenne : images d'animation, images PNG, réglages du calque (tests).
    pub fn chat_handle(&self) -> Arc<Mutex<ChatRecord>> {
        self.chat.clone()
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

fn channel_index(ch: AudioChannel) -> usize {
    match ch {
        AudioChannel::Mic => 0,
        AudioChannel::Desktop => 1,
        AudioChannel::Music => 2,
        AudioChannel::Voice => 3,
    }
}

impl Default for FakeEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamEngine for FakeEngine {
    fn set_chat_layer(&mut self, shown: bool, rect: Transform) {
        self.chat_layer.set(shown, rect, std::time::Instant::now());
        self.chat.lock().unwrap_or_else(|e| e.into_inner()).layer_calls.push((shown, rect));
    }

    fn set_chat_image(&mut self, path: std::path::PathBuf, width: u32, height: u32) {
        let mut rec = self.chat.lock().unwrap_or_else(|e| e.into_inner());
        rec.images.push((path, width, height));
        rec.order.push("image");
    }

    fn output_frames(&self) -> Option<(u64, u64)> {
        *self.output_frames.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set_chat_emotes(&mut self, emotes: Vec<crate::chat_layer::ChatEmoteSlot>) {
        {
            let mut rec = self.chat.lock().unwrap_or_else(|e| e.into_inner());
            rec.emote_calls.push(emotes.clone());
            rec.order.push("emotes");
        }
        self.chat_emotes = emotes;
    }

    fn tick_chat(&mut self, now: std::time::Instant) -> bool {
        let frame = self.chat_layer.frame(now);
        let placed = crate::chat_layer::place_emotes(&frame, &self.chat_emotes, self.format.lock().unwrap().size());
        {
            let mut rec = self.chat.lock().unwrap_or_else(|e| e.into_inner());
            rec.frames.push(frame);
            rec.placed.push(placed);
        }
        frame.moving
    }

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
        self.slide_log.lock().unwrap().push(SlideEvent::Applied(s.name.clone()));
        self.scene = Some(s.name.clone());
        self.music_on_air = s.items.iter().any(|i| matches!(i.kind, ItemKind::Music { .. }));
        self.countdowns = s
            .items
            .iter()
            .filter_map(|i| if let ItemKind::Countdown(c) = &i.kind { Some(c.clone()) } else { None })
            .collect();
        let start = self.countdown_start;
        let now = std::time::SystemTime::now();
        let canvas = self.format.lock().unwrap().size();
        let theme_color = studio_core::theme::background_text_color(&s.items, &self.themes).map(str::to_string);
        let mut renderer = studio_chat_render::shared_text_renderer().lock().unwrap_or_else(|e| e.into_inner());
        *self.fonts.lock().unwrap() = s
            .items
            .iter()
            .filter_map(|i| {
                let (text, style, countdown) = match &i.kind {
                    ItemKind::Text(t) => (t.text.clone(), t.style.clone(), false),
                    ItemKind::Countdown(c) => (c.display(start, now), c.style.clone(), true),
                    _ => return None,
                };
                Some(applied_text(&mut renderer, text, &style, i.transform, canvas, theme_color.as_deref(), countdown))
            })
            .collect();
        Ok(())
    }

    fn start_stream(&mut self, cfg: StreamConfig) -> Result<(), EngineError> {
        if self.streaming {
            return Err(EngineError::AlreadyStreaming);
        }
        cfg.validate()?;
        self.streaming = true;
        *self.started_encoding.lock().unwrap() = Some(self.encoding);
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
            AudioChannel::Music => self.music_volume = v,
            AudioChannel::Voice => self.voice_volume = v,
        }
    }

    fn volume(&self, ch: AudioChannel) -> f32 {
        match ch {
            AudioChannel::Mic => self.mic,
            AudioChannel::Desktop => self.desktop,
            AudioChannel::Music => self.music_volume,
            AudioChannel::Voice => self.voice_volume,
        }
    }

    fn webcam_present(&self) -> bool {
        self.webcam_present
    }

    fn native_preview_attach(&mut self, hwnd: isize, x: i32, y: i32, width: u32, height: u32) -> Result<(), EngineError> {
        self.native = Some((hwnd, width, height));
        self.native_rect = Some((x, y, width, height, true));
        Ok(())
    }

    fn native_preview_place(&mut self, x: i32, y: i32, width: u32, height: u32, visible: bool) -> Result<(), EngineError> {
        if let Some(n) = &mut self.native {
            n.1 = width;
            n.2 = height;
            self.native_rect = Some((x, y, width, height, visible));
        }
        Ok(())
    }

    fn native_preview_detach(&mut self) {
        self.native = None;
        self.native_rect = None;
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

    fn voice_output_devices(&self) -> Vec<String> {
        vec!["Haut-parleurs (Realtek)".to_string(), "JBL QUANTUM600 GAME".to_string(), "JBL QUANTUM600 CHAT".to_string()]
    }

    fn set_voice_device(&mut self, name: Option<String>) -> Result<(), EngineError> {
        self.voice_choice = name;
        Ok(())
    }

    fn voice_level(&mut self) -> Option<f32> {
        self.voice_choice.as_ref().map(|_| if self.muted[3] { 0.0 } else { 0.35 })
    }

    fn set_muted(&mut self, ch: AudioChannel, muted: bool) {
        self.muted[channel_index(ch)] = muted;
    }

    fn muted(&self, ch: AudioChannel) -> bool {
        self.muted[channel_index(ch)]
    }

    fn music_level(&mut self) -> Option<f32> {
        self.music_on_air.then(|| if self.muted[2] { 0.0 } else { 0.4 })
    }

    fn set_alert_layout(&mut self, grid: studio_core::alert::Grid, rect: studio_core::alert::GridRect) {
        self.alert.lock().unwrap().layout = Some((grid, rect));
    }

    fn play_alert(&mut self, video: &std::path::Path) -> bool {
        let mut a = self.alert.lock().unwrap();
        if a.refuse {
            return false;
        }
        a.plays.push(video.to_path_buf());
        true
    }

    fn set_alert_name(&mut self, image: Option<std::path::PathBuf>) {
        self.alert.lock().unwrap().names.push(image);
    }

    fn play_transition(&mut self, video: &std::path::Path) -> bool {
        self.transition_plays.lock().unwrap().push(video.to_path_buf());
        true
    }

    fn slide_frames(&mut self, frames: &[studio_core::slide::Frame]) {
        self.slide_log.lock().unwrap().push(SlideEvent::Frames(frames.to_vec()));
    }

    fn slide_prepare(&mut self, frames: Vec<studio_core::slide::Frame>) {
        self.slide_log.lock().unwrap().push(SlideEvent::Prepare(frames));
    }

    fn play_shader_transition_style(&mut self, effect: &str, style: &str, duration_ms: u32) -> bool {
        self.shader_styles.lock().unwrap().push(style.to_string());
        self.play_shader_transition(effect, duration_ms)
    }

    fn set_theme_chain(&mut self, chain: studio_core::shader::Chain) {
        *self.theme_chain.lock().unwrap() = chain;
    }

    fn play_shader_transition(&mut self, effect: &str, _duration_ms: u32) -> bool {
        // Même journal que les volets vidéo, avec la valeur réservée des transitions shader (`shader:<effet>`).
        self.transition_plays.lock().unwrap().push(std::path::PathBuf::from(format!("shader:{effect}")));
        true
    }

    fn set_webcam_image(&mut self, image: studio_core::webcam_image::WebcamImage) {
        self.webcam_images.lock().unwrap().push(image);
        let mut filter = self.webcam_filter.lock().unwrap();
        // Comme le vrai moteur : pas de filtre tant que tout est neutre, puis il reste posé (valeurs neutres au retour).
        if filter.is_some() || !image.is_neutral() {
            *filter = Some(image);
        }
    }

    fn set_encoding(&mut self, encoding: Encoding) {
        self.encoding = encoding;
    }

    fn set_video_output(&mut self, video: studio_core::format::VideoOutput) -> Result<(), EngineError> {
        *self.video.lock().unwrap() = video;
        Ok(())
    }

    fn set_output_format(&mut self, format: studio_core::format::OutputFormat) -> Result<(), EngineError> {
        if self.streaming {
            return Err(EngineError::AlreadyStreaming);
        }
        *self.format.lock().unwrap() = format;
        Ok(())
    }

    fn output_format(&self) -> studio_core::format::OutputFormat {
        *self.format.lock().unwrap()
    }

    fn set_music_dir(&mut self, dir: std::path::PathBuf) {
        self.music_dir = Some(dir);
    }

    fn levels(&mut self) -> Option<(f32, f32)> {
        let l = |m: bool, v: f32| if m { 0.0 } else { v };
        Some((l(self.muted[0], 0.5), l(self.muted[1], 0.25)))
    }

    fn screens(&self) -> Vec<crate::select::Screen> {
        [("ecran-pc", "AW3423DW"), ("ecran-tv", "LG TV")].map(|(id, name)| crate::select::Screen { id: id.into(), name: name.into() }).to_vec()
    }

    fn set_screen(&mut self, screen: Option<crate::select::Screen>) {
        *self.screen_choice.lock().unwrap() = screen;
    }

    fn webcam_devices(&self) -> Vec<String> {
        vec!["Elgato Facecam".to_string(), "Facecam corrigée (Caméra virtuelle Windows)".to_string()]
    }

    fn set_webcam_device(&mut self, name: Option<String>) -> Result<(), EngineError> {
        self.webcam_choice = name;
        Ok(())
    }

    fn source_issues(&self) -> Vec<String> {
        self.issues.clone()
    }

    fn tick_countdowns(&mut self, now: std::time::SystemTime) {
        self.ticks += 1;
        self.last_tick = Some(now);
        let start = self.countdown_start;
        *self.texts.lock().unwrap() = self.countdowns.iter().map(|c| c.display(start, now)).collect();
        // Comme le vrai moteur : seul le texte est redessiné, la police, la taille et la largeur restent.
        let mut shown = self.countdowns.iter().map(|c| c.display(start, now));
        let mut renderer = studio_chat_render::shared_text_renderer().lock().unwrap_or_else(|e| e.into_inner());
        for t in self.fonts.lock().unwrap().iter_mut().filter(|t| t.countdown) {
            if let Some(text) = shown.next() {
                t.text = text;
                let layout = renderer.layout(&studio_chat_render::TextRequest { text: &t.text, style: &t.style, width: t.width, canvas_height: t.canvas_height, color: t.color });
                (t.lines, t.line_height, t.height) = (layout.lines, layout.line_height, layout.height);
            }
        }
    }

    fn set_countdown_start(&mut self, start: Option<std::time::SystemTime>) {
        self.countdown_start = start;
    }

    fn set_theme_catalog(&mut self, themes: Vec<studio_core::theme::Theme>) {
        self.themes = themes;
    }

    fn stats(&self) -> EngineStats {
        if self.streaming {
            FAKE_STATS
        } else {
            EngineStats::default()
        }
    }
}

/// Texte tel que le vrai moteur le dessinerait : style définitif, couleur, cadre et mise en page.
fn applied_text(
    r: &mut studio_chat_render::TextRenderer,
    text: String,
    style: &studio_core::text_style::TextStyle,
    t: Transform,
    canvas: (u32, u32),
    theme_color: Option<&str>,
    countdown: bool,
) -> crate::AppliedText {
    let style = crate::text::effective_style(r, &text, style, t, canvas);
    let color = studio_core::text_style::resolve_color(&style, theme_color);
    let frame = crate::text::text_frame(t, canvas);
    let layout = r.layout(&studio_chat_render::TextRequest { text: &text, style: &style, width: frame.width, canvas_height: canvas.1, color });
    crate::AppliedText {
        face: style.font.clone(),
        size: style.size_or_default(),
        countdown,
        color,
        width: frame.width,
        canvas_height: canvas.1,
        lines: layout.lines,
        line_height: layout.line_height,
        height: layout.height,
        style,
        text,
    }
}
