//! Tests du coeur de l'application : tout contre des faux (moteur, API Twitch, coffre), jamais de
//! réseau externe. Les appels d'authentification passent par un faux serveur local (wiremock).

use serde_json::{json, Value};
use studio_app::dto::*;
use studio_core::countdown::Countdown;
use studio_core::scene::{default_scenes, ItemKind, Scene, SceneItem, Transform};

// ---------------------------------------------------------------------------------------------
// DTO de scène

const FIXTURE: &str = include_str!("fixtures/scenes.json");

/// Remplace chaque nombre par sa valeur `f64` (`0` et `0.0` deviennent identiques).
fn norm(v: &Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64().unwrap()),
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), norm(v))).collect()),
        other => other.clone(),
    }
}

#[test]
fn le_json_de_reference_du_contrat_typescript_fait_l_aller_retour() {
    // Le fichier fixtures/scenes.json est copié des types de ui/src/main/api.ts (defaultScenes).
    let dtos: Vec<SceneDto> = serde_json::from_str(FIXTURE).unwrap();
    assert_eq!(dtos.len(), 6);
    let scenes: Vec<Scene> = dtos.into_iter().map(|d| d.into_scene().unwrap()).collect();
    validate_scene_list(&scenes).unwrap();
    let back: Vec<SceneDto> = scenes.iter().map(SceneDto::from).collect();
    let out = serde_json::to_value(&back).unwrap();
    assert_eq!(norm(&out), norm(&serde_json::from_str::<Value>(FIXTURE).unwrap()));
    // Les noms de champs et la balise `type` sont ceux du TypeScript, nombres entiers pour la durée.
    let first = &out[0]["items"][2]["kind"];
    assert_eq!(first["type"], "Countdown");
    assert_eq!(first["durationSecs"], json!(300u64));
    assert!(first.get("targetUnixSecs").is_none(), "l'échéance n'est plus enregistrée");
    assert!(out[1]["items"][0]["kind"].as_object().unwrap().len() == 1);
}

#[test]
fn les_scenes_par_defaut_font_l_aller_retour_sans_bruit_decimal() {
    let defaults = default_scenes();
    let json = serde_json::to_string(&defaults.iter().map(SceneDto::from).collect::<Vec<_>>()).unwrap();
    assert!(json.contains("\"x\":0.72"), "{json}");
    let back: Vec<Scene> = serde_json::from_str::<Vec<SceneDto>>(&json)
        .unwrap()
        .into_iter()
        .map(|d| d.into_scene().unwrap())
        .collect();
    assert_eq!(back, defaults);
}

fn dto_with(kind: ItemKindDto, t: [f64; 4]) -> SceneDto {
    SceneDto {
        id: String::new(),
        name: "S".into(),
        items: vec![SceneItemDto { kind, transform: TransformDto { x: t[0], y: t[1], w: t[2], h: t[3] }, mirror: false, visible: true }],
        transition: None,
        shortcut: None,
        game_muted: false,
    }
}

#[test]
fn les_transforms_hors_image_sont_bornes() {
    let s = dto_with(ItemKindDto::Screen, [0.9, -3.0, 0.5, 7.0]).into_scene().unwrap();
    let t = s.items[0].transform;
    assert_eq!(t, Transform { x: 0.5, y: 0.0, w: 0.5, h: 1.0 });
    let s = dto_with(ItemKindDto::Screen, [1e300, -1e300, -2.0, 1e300]).into_scene().unwrap();
    assert_eq!(s.items[0].transform, Transform { x: 1.0, y: 0.0, w: 0.0, h: 1.0 });
}

#[test]
fn nan_et_infini_dans_un_transform_sont_refuses_sans_panique() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for i in 0..4 {
            let mut t = [0.1, 0.1, 0.5, 0.5];
            t[i] = bad;
            assert!(dto_with(ItemKindDto::Screen, t).into_scene().is_err(), "{bad} en {i}");
        }
    }
}

#[test]
fn durees_hostiles_du_compte_a_rebours() {
    let kind = |secs: &str| format!(r#"{{"name":"S","items":[{{"kind":{{"type":"Countdown","durationSecs":{secs}}},"transform":{{"x":0,"y":0,"w":1,"h":1}}}}]}}"#);
    for ok in ["0", "300", "300.9", "86400"] {
        let d: SceneDto = serde_json::from_str(&kind(ok)).unwrap();
        assert!(d.into_scene().is_ok(), "{ok}");
    }
    for bad in ["-1", "-9223372036854775808", "1e30", "86401", "18446744073709551616", "1e400", "\"12\"", "null"] {
        let parsed = serde_json::from_str::<SceneDto>(&kind(bad)).and_then(|d| {
            d.into_scene().map_err(|e| serde::de::Error::custom(e.to_string()))
        });
        assert!(parsed.is_err(), "{bad} aurait dû être refusé");
    }
    // Construit à la main (hors JSON) : le même plafond s'applique.
    for huge in [u64::MAX, MAX_DURATION_SECS + 1] {
        let r = dto_with(ItemKindDto::Countdown { duration_secs: huge }, [0.0, 0.0, 1.0, 1.0]).into_scene();
        assert!(r.is_err(), "{huge}");
    }
}

#[test]
fn un_ancien_fichier_a_echeance_absolue_reste_lisible_avec_cinq_minutes() {
    // Format d'avant : seulement `targetUnixSecs`. La durée est inconnue : 5 minutes ; l'échéance est ignorée.
    let old = r#"{"name":"S","items":[{"kind":{"type":"Countdown","targetUnixSecs":1796400000},"transform":{"x":0,"y":0,"w":1,"h":1}}]}"#;
    let scene = serde_json::from_str::<SceneDto>(old).unwrap().into_scene().unwrap();
    assert_eq!(scene.items[0].kind, ItemKind::Countdown(Countdown::new(Duration::from_secs(300))));
}

#[test]
fn validation_des_noms_du_texte_et_du_nombre_d_elements() {
    let item = || SceneItemDto { kind: ItemKindDto::Screen, transform: TransformDto { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, mirror: false, visible: true };
    let named = |n: &str| SceneDto { id: String::new(), name: n.into(), items: vec![], transition: None, shortcut: None, game_muted: false };
    assert!(named("").into_scene().is_err());
    assert!(named("   ").into_scene().is_err());
    assert!(named(&"é".repeat(MAX_NAME_CHARS)).into_scene().is_ok());
    assert!(named(&"é".repeat(MAX_NAME_CHARS + 1)).into_scene().is_err());

    let mut d = named("S");
    d.items = (0..MAX_ITEMS).map(|_| item()).collect();
    assert!(d.clone().into_scene().is_ok());
    d.items.push(item());
    let e = d.into_scene().unwrap_err();
    assert!(e.to_string().contains("50"), "{e}");

    let text = |n: usize| dto_with(ItemKindDto::Text { text: "é".repeat(n) }, [0.0, 0.0, 1.0, 1.0]);
    assert!(text(MAX_TEXT_CHARS).into_scene().is_ok(), "500 caractères (pas octets)");
    assert!(text(MAX_TEXT_CHARS + 1).into_scene().is_err());
}

#[test]
fn liste_de_scenes_noms_vides_ou_en_double_refuses() {
    let s = |n: &str| Scene { id: String::new(), name: n.into(), items: vec![], transition: None, shortcut: None, game_muted: false };
    assert!(validate_scene_list(&[s("A"), s("B")]).is_ok());
    assert!(validate_scene_list(&[s("A"), s("A")]).is_err());
    assert!(validate_scene_list(&[s("A"), s(" ")]).is_err());
    let many: Vec<Scene> = (0..=MAX_SCENES).map(|i| s(&format!("S{i}"))).collect();
    assert!(validate_scene_list(&many).is_err());
}

#[test]
fn json_malforme_ou_de_mauvais_type_est_une_erreur_pas_une_panique() {
    for bad in [
        r#"{"name":"S"}"#,
        r#"{"name":1,"items":[]}"#,
        r#"{"name":"S","items":[{"kind":{"type":"Inconnu"},"transform":{"x":0,"y":0,"w":1,"h":1}}]}"#,
        r#"{"name":"S","items":[{"kind":{"type":"Text"},"transform":{"x":0,"y":0,"w":1,"h":1}}]}"#,
        r#"{"name":"S","items":[{"kind":{"type":"Screen"},"transform":{"x":"a","y":0,"w":1,"h":1}}]}"#,
        r#"{"name":"S","items":[{"kind":{"type":"Screen"},"transform":{"x":1e999,"y":0,"w":1,"h":1}}]}"#,
    ] {
        assert!(serde_json::from_str::<SceneDto>(bad).is_err(), "{bad}");
    }
}

#[test]
fn les_formes_de_sortie_ont_les_noms_du_contrat() {
    let stats = StatsDto {
        viewers: None,
        uptime_secs: 5,
        engine: EngineStatsDto { bitrate_kbps: 1, dropped_frames: 2, fps: Some(3.0), cpu_pct: Some(4.0), gpu_pct: None },
    };
    assert_eq!(
        serde_json::to_value(&stats).unwrap(),
        json!({"viewers": null, "uptimeSecs": 5, "engine": {"bitrateKbps":1,"droppedFrames":2,"fps":3.0,"cpuPct":4.0,"gpuPct":null}})
    );
    let status = StatusDto { streaming: false, webcam_present: true, logged_in: false, current_scene: None, preview_detached: false, output_format: "16:9".into(), warning: None };
    assert_eq!(
        serde_json::to_value(&status).unwrap(),
        json!({"streaming": false, "webcamPresent": true, "loggedIn": false, "currentScene": null, "previewDetached": false, "outputFormat": "16:9"})
    );
    assert_eq!(serde_json::to_value(LoginPollDto { state: LoginState::Pending }).unwrap(), json!({"state":"pending"}));
    assert_eq!(serde_json::to_value(LoginPollDto { state: LoginState::Denied }).unwrap(), json!({"state":"denied"}));
    assert_eq!(
        serde_json::to_value(DeviceCodeDto { user_code: "A".into(), verification_uri: "u".into() }).unwrap(),
        json!({"userCode":"A","verificationUri":"u"})
    );
    assert_eq!(serde_json::from_str::<ChannelDto>("\"Mic\"").unwrap(), ChannelDto::Mic);
    assert!(serde_json::from_str::<ChannelDto>("\"mic\"").is_err());
}

// ---------------------------------------------------------------------------------------------
// Faux et outils pour AppCore

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use studio_app::global_shortcuts::GlobalShortcuts;
use studio_app::{
    lan_address, AppCore, AppDeps, ChatBackend, Clock, CommandError, SceneFile, DEFAULT_INGEST_URL,
};
use studio_core::config::Config;
use studio_engine::{
    AudioChannel, EngineError, EngineStats, FakeEngine, StreamConfig, StreamEngine,
};
use studio_twitch::auth::{MemoryStore, Token, TokenStore};
use studio_twitch::{ChatStream, StreamKey, TwitchApi, TwitchError, TwitchUser};
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SECRET_KEY: &str = "live_424242_TOPSECRETSTREAMKEY";
const ACCESS: &str = "ACCESSTOKEN-abcdef";
const REFRESH: &str = "REFRESHTOKEN-ghijkl";

/// Arrêt d'un appel du moteur, pour les tests de concurrence : une seule fois, l'appel nommé signale son arrivée puis
/// attend d'être relâché (verrou du moteur tenu, comme pendant un vrai appel lent).
#[derive(Default)]
struct Gate(Mutex<Option<Stop>>);

/// Arrêt armé : appel visé, avis d'arrivée, attente de la relâche.
struct Stop {
    call: &'static str,
    reached: std::sync::mpsc::Sender<()>,
    release: std::sync::mpsc::Receiver<()>,
}

impl Gate {
    /// Arme l'arrêt sur l'appel `call` ; rend l'avis d'arrivée et la commande de relâche.
    fn arm(&self, call: &'static str) -> (std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
        let (reached, reached_rx) = std::sync::mpsc::channel();
        let (release_tx, release) = std::sync::mpsc::channel();
        *self.0.lock().unwrap() = Some(Stop { call, reached, release });
        (reached_rx, release_tx)
    }

    fn pass(&self, call: &str) {
        let armed = {
            let mut g = self.0.lock().unwrap();
            if g.as_ref().is_some_and(|s| s.call == call) { g.take() } else { None }
        };
        if let Some(stop) = armed {
            let _ = stop.reached.send(());
            let _ = stop.release.recv();
        }
    }
}

/// Moteur qui enveloppe `FakeEngine` et mémorise la configuration reçue.
struct RecEngine {
    inner: FakeEngine,
    started: Arc<Mutex<Option<StreamConfig>>>,
    starts: Arc<AtomicUsize>,
    ticks: Arc<AtomicUsize>,
    fail_start: Option<EngineError>,
    /// Caméras demandées au moteur, dans l'ordre.
    webcams: Arc<Mutex<Vec<Option<String>>>>,
    gate: Arc<Gate>,
}

impl StreamEngine for RecEngine {
    fn set_chat_layer(&mut self, shown: bool, rect: Transform) {
        self.gate.pass("set_chat_layer");
        self.inner.set_chat_layer(shown, rect)
    }
    fn set_theme_chain(&mut self, chain: studio_core::shader::Chain) {
        self.gate.pass("set_theme_chain");
        self.inner.set_theme_chain(chain)
    }
    fn output_frames(&self) -> Option<(u64, u64)> {
        self.inner.output_frames()
    }
    fn tick_chat(&mut self, now: std::time::Instant) -> bool {
        self.inner.tick_chat(now)
    }
    fn apply_scene(&mut self, s: &Scene) -> Result<(), EngineError> {
        self.gate.pass("apply_scene");
        self.inner.apply_scene(s)
    }
    fn source_issues(&self) -> Vec<String> {
        self.inner.source_issues()
    }
    fn webcam_devices(&self) -> Vec<String> {
        self.inner.webcam_devices()
    }
    fn microphone_devices(&self) -> Vec<String> {
        self.inner.microphone_devices()
    }
    fn set_microphone_device(&mut self, name: Option<String>) -> Result<(), EngineError> {
        self.inner.set_microphone_device(name)
    }
    fn voice_output_devices(&self) -> Vec<String> {
        self.inner.voice_output_devices()
    }
    fn set_voice_device(&mut self, name: Option<String>) -> Result<(), EngineError> {
        self.inner.set_voice_device(name)
    }
    fn voice_level(&mut self) -> Option<f32> {
        self.inner.voice_level()
    }
    fn set_muted(&mut self, ch: AudioChannel, muted: bool) {
        self.inner.set_muted(ch, muted)
    }
    fn muted(&self, ch: AudioChannel) -> bool {
        self.inner.muted(ch)
    }
    fn levels(&mut self) -> Option<(f32, f32)> {
        self.inner.levels()
    }
    fn music_level(&mut self) -> Option<f32> {
        self.inner.music_level()
    }
    fn set_music_dir(&mut self, dir: PathBuf) {
        self.inner.set_music_dir(dir)
    }
    fn play_transition(&mut self, video: &std::path::Path) -> bool {
        self.inner.play_transition(video)
    }
    fn play_shader_transition(&mut self, effect: &str, duration_ms: u32) -> bool {
        self.inner.play_shader_transition(effect, duration_ms)
    }
    fn slide_frames(&mut self, frames: &[studio_core::slide::Frame]) {
        self.inner.slide_frames(frames)
    }
    fn slide_prepare(&mut self, frames: Vec<studio_core::slide::Frame>) {
        self.inner.slide_prepare(frames)
    }
    fn set_alert_layout(&mut self, grid: studio_core::alert::Grid, rect: studio_core::alert::GridRect) {
        self.inner.set_alert_layout(grid, rect)
    }
    fn play_alert(&mut self, video: &std::path::Path) -> bool {
        self.inner.play_alert(video)
    }
    fn set_alert_name(&mut self, image: Option<PathBuf>) {
        self.inner.set_alert_name(image)
    }
    fn set_webcam_image(&mut self, image: studio_core::webcam_image::WebcamImage) {
        self.gate.pass("set_webcam_image");
        self.inner.set_webcam_image(image)
    }
    fn set_output_format(&mut self, format: studio_core::format::OutputFormat) -> Result<(), EngineError> {
        self.inner.set_output_format(format)
    }
    fn output_format(&self) -> studio_core::format::OutputFormat {
        self.inner.output_format()
    }
    fn native_preview_attach(&mut self, hwnd: isize, x: i32, y: i32, width: u32, height: u32) -> Result<(), EngineError> {
        self.inner.native_preview_attach(hwnd, x, y, width, height)
    }
    fn native_preview_place(&mut self, x: i32, y: i32, width: u32, height: u32, visible: bool) -> Result<(), EngineError> {
        self.inner.native_preview_place(x, y, width, height, visible)
    }
    fn native_preview_detach(&mut self) {
        self.inner.native_preview_detach()
    }
    fn native_preview_active(&self) -> bool {
        self.inner.native_preview_active()
    }
    fn set_webcam_device(&mut self, name: Option<String>) -> Result<(), EngineError> {
        self.gate.pass("set_webcam_device");
        self.webcams.lock().unwrap().push(name.clone());
        self.inner.set_webcam_device(name)
    }
    fn start_stream(&mut self, cfg: StreamConfig) -> Result<(), EngineError> {
        if let Some(e) = &self.fail_start {
            return Err(e.clone());
        }
        self.starts.fetch_add(1, Ordering::SeqCst);
        *self.started.lock().unwrap() = Some(cfg.clone());
        self.inner.start_stream(cfg)
    }
    fn stop_stream(&mut self) {
        self.inner.stop_stream()
    }
    fn set_volume(&mut self, ch: AudioChannel, v: f32) {
        self.inner.set_volume(ch, v)
    }
    fn volume(&self, ch: AudioChannel) -> f32 {
        self.inner.volume(ch)
    }
    fn stats(&self) -> EngineStats {
        self.inner.stats()
    }
    fn tick_countdowns(&mut self, now: std::time::SystemTime) {
        self.ticks.fetch_add(1, Ordering::SeqCst);
        self.inner.tick_countdowns(now)
    }
    fn set_countdown_start(&mut self, start: Option<std::time::SystemTime>) {
        self.inner.set_countdown_start(start)
    }
    fn webcam_present(&self) -> bool {
        self.inner.webcam_present()
    }
}

#[derive(Default)]
struct FakeTwitch {
    key_calls: AtomicUsize,
    viewer_calls: AtomicUsize,
    user_calls: AtomicUsize,
    key_unauthorized: AtomicUsize,
    viewer_delay: Mutex<Duration>,
    key_delay: Mutex<Duration>,
    key_error: Mutex<Option<TwitchError>>,
    viewers: Mutex<Option<Result<Option<u32>, TwitchError>>>,
    user: Mutex<Option<TwitchUser>>,
    sessions: Mutex<Vec<(String, String)>>,
    /// Envois de profil reçus : (titre, identifiant de catégorie, tags).
    updates: Mutex<Vec<(String, String, Vec<String>)>>,
    update_error: Mutex<Option<TwitchError>>,
    update_unauthorized: AtomicUsize,
    update_delay: Mutex<Duration>,
    categories: Mutex<Vec<studio_twitch::TwitchCategory>>,
    searches: Mutex<Vec<String>>,
    channel: Mutex<Option<studio_twitch::TwitchChannel>>,
    channel_reads: AtomicUsize,
}

impl FakeTwitch {
    fn new() -> Arc<Self> {
        let f = Self::default();
        *f.user.lock().unwrap() = Some(TwitchUser { id: "777".into(), login: "moncanal".into() });
        Arc::new(f)
    }
}

#[async_trait]
impl TwitchApi for FakeTwitch {
    async fn ban_user(&self, _: &str, _: &str) -> Result<(), TwitchError> {
        Ok(())
    }
    async fn add_moderator(&self, _: &str) -> Result<(), TwitchError> {
        Ok(())
    }
    async fn send_message(&self, _: &str) -> Result<(), TwitchError> {
        Ok(())
    }
    async fn get_stream_key(&self) -> Result<StreamKey, TwitchError> {
        self.key_calls.fetch_add(1, Ordering::SeqCst);
        let d = *self.key_delay.lock().unwrap();
        if !d.is_zero() {
            tokio::time::sleep(d).await;
        }
        if let Some(e) = self.key_error.lock().unwrap().clone() {
            return Err(e);
        }
        let left = self.key_unauthorized.load(Ordering::SeqCst);
        if left > 0 {
            self.key_unauthorized.store(left - 1, Ordering::SeqCst);
            return Err(TwitchError::Unauthorized);
        }
        Ok(StreamKey::new(SECRET_KEY.to_string()))
    }
    async fn get_viewer_count(&self) -> Result<Option<u32>, TwitchError> {
        self.viewer_calls.fetch_add(1, Ordering::SeqCst);
        let d = *self.viewer_delay.lock().unwrap();
        if !d.is_zero() {
            tokio::time::sleep(d).await;
        }
        self.viewers.lock().unwrap().clone().unwrap_or(Ok(None))
    }
    async fn get_user(&self) -> Result<TwitchUser, TwitchError> {
        self.user_calls.fetch_add(1, Ordering::SeqCst);
        self.user.lock().unwrap().clone().ok_or(TwitchError::Unauthorized)
    }
    async fn update_channel(&self, title: &str, game_id: &str, tags: &[String]) -> Result<(), TwitchError> {
        let d = *self.update_delay.lock().unwrap();
        if !d.is_zero() {
            tokio::time::sleep(d).await;
        }
        let left = self.update_unauthorized.load(Ordering::SeqCst);
        if left > 0 {
            self.update_unauthorized.store(left - 1, Ordering::SeqCst);
            return Err(TwitchError::Unauthorized);
        }
        if let Some(e) = self.update_error.lock().unwrap().clone() {
            return Err(e);
        }
        self.updates.lock().unwrap().push((title.to_string(), game_id.to_string(), tags.to_vec()));
        Ok(())
    }
    async fn get_channel(&self) -> Result<studio_twitch::TwitchChannel, TwitchError> {
        self.channel_reads.fetch_add(1, Ordering::SeqCst);
        self.channel.lock().unwrap().clone().ok_or(TwitchError::Other("réseau : coupé".into()))
    }
    async fn search_categories(&self, query: &str) -> Result<Vec<studio_twitch::TwitchCategory>, TwitchError> {
        self.searches.lock().unwrap().push(query.to_string());
        Ok(self.categories.lock().unwrap().clone())
    }
    fn set_session(&self, access_token: &str, user_id: &str) {
        self.sessions.lock().unwrap().push((access_token.to_string(), user_id.to_string()));
    }
}

struct FakeChat {
    catalog: Mutex<Result<HashMap<String, String>, TwitchError>>,
}

#[async_trait]
impl ChatBackend for FakeChat {
    async fn badge_catalog(&self) -> Result<HashMap<String, String>, TwitchError> {
        self.catalog.lock().unwrap().clone()
    }
    fn open_stream(&self) -> ChatStream {
        // Aucun serveur ne répond ici : le flux réessaie en silence jusqu'à sa fermeture.
        struct NoSub;
        #[async_trait]
        impl studio_twitch::ChatSubscriber for NoSub {
            async fn subscribe_chat(&self, _: &str) -> Result<(), TwitchError> {
                Ok(())
            }
        }
        ChatStream::connect("ws://127.0.0.1:1/".into(), Arc::new(NoSub))
    }
}

static DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let n = DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("obs-leger-app-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn t0() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

#[derive(Clone)]
struct TestClock(Arc<Mutex<SystemTime>>);

impl TestClock {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(t0())))
    }
    fn advance(&self, d: Duration) {
        let mut g = self.0.lock().unwrap();
        *g += d;
    }
    fn clock(&self) -> Clock {
        let c = self.0.clone();
        Arc::new(move || *c.lock().unwrap())
    }
}

struct Env {
    app: Arc<AppCore>,
    twitch: Arc<FakeTwitch>,
    store: Arc<MemoryStore>,
    clock: TestClock,
    started: Arc<Mutex<Option<StreamConfig>>>,
    starts: Arc<AtomicUsize>,
    ticks: Arc<AtomicUsize>,
    texts: Arc<Mutex<Vec<String>>>,
    fonts: Arc<Mutex<Vec<studio_engine::AppliedText>>>,
    chat: Arc<Mutex<studio_engine::ChatRecord>>,
    output: Arc<Mutex<Option<(u64, u64)>>>,
    plays: Arc<Mutex<Vec<PathBuf>>>,
    slide: Arc<Mutex<Vec<studio_engine::SlideEvent>>>,
    alert: Arc<Mutex<studio_engine::AlertRecord>>,
    format: Arc<Mutex<studio_core::format::OutputFormat>>,
    images: Arc<Mutex<Vec<studio_core::webcam_image::WebcamImage>>>,
    webcams: Arc<Mutex<Vec<Option<String>>>>,
    chain: Arc<Mutex<studio_core::shader::Chain>>,
    gate: Arc<Gate>,
    dir: PathBuf,
}

struct Opts {
    webcam: bool,
    logged_in: bool,
    channel: &'static str,
    auth_url: String,
    fail_start: Option<EngineError>,
    expires_in: Duration,
    issues: Vec<String>,
    /// Aucune alerte livrée : l'alerte de sub est absente.
    no_alert: bool,
    /// Enregistreur des raccourcis clavier globaux (aucun par défaut).
    global_shortcuts: Option<Arc<dyn GlobalShortcuts>>,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            webcam: true,
            logged_in: true,
            channel: "moncanal",
            auth_url: "http://127.0.0.1:1".into(),
            fail_start: None,
            expires_in: Duration::from_secs(3 * 3600),
            issues: Vec::new(),
            no_alert: false,
            global_shortcuts: None,
        }
    }
}

fn token(clock: &TestClock, expires_in: Duration) -> Token {
    Token { access_token: ACCESS.into(), refresh_token: REFRESH.into(), expires_at: *clock.0.lock().unwrap() + expires_in }
}

fn env(o: Opts) -> Env {
    env_in(temp_dir(), o)
}

/// Comme `env`, dans un dossier donné (relance de l'application sur les mêmes fichiers).
fn env_in(dir: PathBuf, o: Opts) -> Env {
    let clock = TestClock::new();
    let twitch = FakeTwitch::new();
    let store = Arc::new(MemoryStore::default());
    if o.logged_in {
        store.store_token(&token(&clock, o.expires_in)).unwrap();
    }
    let started = Arc::new(Mutex::new(None));
    let starts = Arc::new(AtomicUsize::new(0));
    let ticks = Arc::new(AtomicUsize::new(0));
    let inner = if !o.issues.is_empty() {
        FakeEngine::with_issues(o.issues.clone())
    } else if o.webcam {
        FakeEngine::new()
    } else {
        FakeEngine::without_webcam()
    };
    let texts = inner.countdown_texts_handle();
    let fonts = inner.text_fonts_handle();
    let chat_rec = inner.chat_handle();
    let output = inner.output_frames_handle();
    let plays = inner.transition_plays_handle();
    let slide = inner.slide_log_handle();
    let alert = inner.alert_handle();
    let format = inner.output_format_handle();
    let images = inner.webcam_images_handle();
    let chain = inner.theme_chain_handle();
    let webcams = Arc::new(Mutex::new(Vec::new()));
    let gate = Arc::new(Gate::default());
    let engine = RecEngine {
        inner,
        started: started.clone(),
        starts: starts.clone(),
        ticks: ticks.clone(),
        fail_start: o.fail_start,
        webcams: webcams.clone(),
        gate: gate.clone(),
    };
    let chat = Arc::new(FakeChat { catalog: Mutex::new(Ok(HashMap::new())) });
    let mut deps = AppDeps::new(
        Box::new(engine),
        twitch.clone(),
        chat,
        store.clone(),
        Config { client_id: "cid".into(), channel_login: o.channel.into() },
        dir.join("scenes.json"),
    );
    deps.auth_url = o.auth_url;
    deps.clock = clock.clock();
    deps.settings.profile_retry_interval = Duration::from_millis(150);
    deps.settings.chat_host = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
    deps.settings.chat_port = 0;
    deps.settings.builtin_theme_dirs = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../themes")];
    deps.settings.builtin_transition_dirs = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../transitions")];
    deps.settings.builtin_alert_dirs = if o.no_alert {
        Vec::new()
    } else {
        vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../alertes")]
    };
    deps.global_shortcuts = o.global_shortcuts;
    Env { app: Arc::new(AppCore::new(deps)), twitch, store, clock, started, starts, ticks, texts, fonts, chat: chat_rec, output, plays, slide, alert, format, images, webcams, chain, gate, dir }
}

fn scene_dto(name: &str) -> SceneDto {
    SceneDto {
        id: String::new(),
        name: name.into(),
        items: vec![SceneItemDto { kind: ItemKindDto::Screen, transform: TransformDto { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, mirror: false, visible: true }],
        transition: None,
        shortcut: None,
        game_muted: false,
    }
}

// ---------------------------------------------------------------------------------------------
// Scènes

#[tokio::test]
async fn list_scenes_donne_les_scenes_par_defaut_au_premier_lancement() {
    let e = env(Opts::default());
    let list = e.app.list_scenes();
    let names: Vec<&str> = list.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Démarrage", "Jeu", "Jeu + Webcam", "Webcam", "Pause", "Fin"]);
    assert!(e.app.get_status().await.warning.is_none());
}

#[tokio::test]
async fn la_scene_initiale_est_appliquee_au_moteur_une_seule_fois() {
    let e = env(Opts::default());
    assert_eq!(e.app.get_status().await.current_scene, None);
    e.app.apply_initial_scene();
    assert_eq!(e.app.get_status().await.current_scene.as_deref(), Some("Démarrage"));
    // Ne remplace jamais une scène déjà choisie.
    e.app.apply_scene("Jeu").unwrap();
    e.app.apply_initial_scene();
    assert_eq!(e.app.get_status().await.current_scene.as_deref(), Some("Jeu"));
}

#[tokio::test]
async fn le_compte_a_rebours_par_defaut_dure_cinq_minutes() {
    let e = env(Opts::default());
    let json = serde_json::to_value(e.app.list_scenes()).unwrap();
    assert_eq!(json[0]["items"][2]["kind"]["durationSecs"].as_u64(), Some(300), "{json}");
}

fn texts(e: &Env) -> Vec<String> {
    e.texts.lock().unwrap().clone()
}

#[tokio::test]
async fn la_police_du_texte_suit_la_boite_et_ne_change_pas_a_chaque_seconde() {
    let e = env(Opts::default());
    e.app.apply_initial_scene();
    let fonts = |e: &Env| e.fonts.lock().unwrap().clone();
    let avant = fonts(&e);
    let compte = avant.iter().find(|t| t.countdown).expect("compte à rebours");
    let sous_titre = avant.iter().find(|t| t.text == "Bienvenue").expect("sous-titre");
    let titre = avant.iter().find(|t| t.text == "Le direct commence bientôt").expect("titre");
    assert_eq!(compte.face, studio_engine::text::TEXT_FACE);
    assert_eq!(sous_titre.face, studio_engine::text::TEXT_FACE);
    assert!(compte.size > sous_titre.size, "{} contre {}", compte.size, sous_titre.size);
    assert!(compte.size >= titre.size);
    assert!(sous_titre.size >= studio_engine::text::MIN_FONT_PX);
    // Les secondes passent : le texte change, jamais la police ni la taille.
    e.app.start_stream().await.unwrap();
    e.clock.advance(Duration::from_secs(10));
    e.app.tick_countdowns();
    let apres = fonts(&e);
    let compte2 = apres.iter().find(|t| t.countdown).unwrap();
    assert_eq!(compte2.text, "04:50");
    assert_eq!((compte2.face.as_str(), compte2.size), (compte.face.as_str(), compte.size));
    assert_eq!(apres.len(), avant.len());
}

#[tokio::test]
async fn le_compte_a_rebours_demarre_a_pleine_duree_au_lancement_du_direct() {
    // Défaut d'origine : l'appli est lancée, 10 minutes passent, puis le direct démarre.
    let e = env(Opts::default());
    e.app.apply_initial_scene();
    e.clock.advance(Duration::from_secs(600));
    e.app.tick_countdowns();
    assert_eq!(texts(&e), ["05:00"], "hors antenne : durée entière, figée");
    e.app.start_stream().await.unwrap();
    assert_eq!(texts(&e), ["05:00"], "au lancement : pleine durée");
    e.clock.advance(Duration::from_secs(10));
    e.app.tick_countdowns();
    assert_eq!(texts(&e), ["04:50"]);
    e.clock.advance(Duration::from_secs(10_000));
    e.app.tick_countdowns();
    assert_eq!(texts(&e), ["00:00"], "à zéro il reste à 00:00");
    // Arrêt du direct : retour à la durée entière, figée.
    e.app.stop_stream();
    assert_eq!(texts(&e), ["05:00"]);
    e.clock.advance(Duration::from_secs(60));
    e.app.tick_countdowns();
    assert_eq!(texts(&e), ["05:00"]);
}

#[tokio::test]
async fn le_compte_a_rebours_repart_a_chaque_arrivee_de_sa_scene_pendant_le_direct() {
    let e = env(Opts::default());
    e.app.apply_initial_scene();
    e.app.start_stream().await.unwrap();
    e.clock.advance(Duration::from_secs(120));
    e.app.tick_countdowns();
    assert_eq!(texts(&e), ["03:00"]);
    // Pause arrive à l'antenne : son compte à rebours part à pleine durée.
    e.app.apply_scene("Pause").unwrap();
    assert_eq!(texts(&e), ["05:00"]);
    e.clock.advance(Duration::from_secs(30));
    e.app.tick_countdowns();
    assert_eq!(texts(&e), ["04:30"]);
    // Ré-appliquer la même scène sans la changer ne le relance pas.
    e.app.apply_scene("Pause").unwrap();
    assert_eq!(texts(&e), ["04:30"]);
    // Retour à Démarrage : il repart aussi.
    e.app.apply_scene("Jeu").unwrap();
    e.clock.advance(Duration::from_secs(50));
    e.app.apply_scene("Démarrage").unwrap();
    assert_eq!(texts(&e), ["05:00"]);
}

#[tokio::test]
async fn modifier_la_duree_pendant_qu_il_tourne_le_relance_a_la_nouvelle_duree() {
    let e = env(Opts::default());
    e.app.apply_initial_scene();
    e.app.start_stream().await.unwrap();
    e.clock.advance(Duration::from_secs(100));
    e.app.tick_countdowns();
    assert_eq!(texts(&e), ["03:20"]);
    let mut dto = e.app.list_scenes().into_iter().find(|s| s.name == "Démarrage").unwrap();
    for it in &mut dto.items {
        if let ItemKindDto::Countdown { duration_secs } = &mut it.kind {
            *duration_secs = 600;
        }
    }
    e.app.save_scene(dto).unwrap();
    assert_eq!(texts(&e), ["10:00"]);
    // La durée enregistrée est la durée saisie, pas une échéance.
    let json = serde_json::to_string(&e.app.list_scenes()).unwrap();
    assert!(json.contains("\"durationSecs\":600") && !json.contains("targetUnixSecs"), "{json}");
}

#[tokio::test]
async fn tick_countdowns_appelle_le_moteur_et_la_minuterie_le_repete() {
    let e = env(Opts::default());
    e.app.tick_countdowns();
    assert_eq!(e.ticks.load(Ordering::SeqCst), 1);
    let handle = e.app.spawn_countdown_tick(Duration::from_millis(20));
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert!(e.ticks.load(Ordering::SeqCst) >= 4, "{}", e.ticks.load(Ordering::SeqCst));
    handle.abort();
}

#[tokio::test]
async fn apply_scene_met_la_scene_a_l_antenne_et_get_status_la_rapporte() {
    let e = env(Opts::default());
    assert_eq!(e.app.get_status().await.current_scene, None);
    e.app.apply_scene("Jeu + Webcam").unwrap();
    assert_eq!(e.app.get_status().await.current_scene.as_deref(), Some("Jeu + Webcam"));
}

#[tokio::test]
async fn apply_scene_inconnue_est_refusee_et_ne_change_rien() {
    let e = env(Opts::default());
    e.app.apply_scene("Jeu").unwrap();
    let err = e.app.apply_scene("Nexiste pas").unwrap_err();
    assert_eq!(err.code, "scene_inconnue");
    assert_eq!(e.app.get_status().await.current_scene.as_deref(), Some("Jeu"));
}

#[tokio::test]
async fn webcam_absente_garde_la_scene_precedente_et_donne_un_code_typé() {
    let e = env(Opts { webcam: false, ..Opts::default() });
    e.app.apply_scene("Jeu").unwrap();
    let err = e.app.apply_scene("Webcam").unwrap_err();
    assert_eq!(err.code, "webcam_absente");
    assert_eq!(err, CommandError::webcam_absente());
    let st = e.app.get_status().await;
    assert_eq!(st.current_scene.as_deref(), Some("Jeu"));
    assert!(!st.webcam_present);
    let json = serde_json::to_value(&err).unwrap();
    assert_eq!(json["code"], "webcam_absente");
    assert!(json["message"].as_str().unwrap().contains("webcam"));
}

#[tokio::test]
async fn save_scene_remplace_persiste_et_reapplique_si_active() {
    let e = env(Opts::default());
    e.app.apply_scene("Jeu").unwrap();
    let mut s = scene_dto("Jeu");
    s.items.push(SceneItemDto { kind: ItemKindDto::Text { text: "Salut".into() }, transform: TransformDto { x: 0.1, y: 0.1, w: 0.5, h: 0.2 }, mirror: false, visible: true });
    e.app.save_scene(s.clone()).unwrap();
    let got = e.app.list_scenes().into_iter().find(|x| x.name == "Jeu").unwrap();
    // L'interface n'envoie pas d'identifiant : la scène garde celui qu'elle avait.
    assert_eq!(got.id, "jeu");
    s.id = got.id.clone();
    assert_eq!(got, s);
    assert_eq!(e.app.list_scenes().len(), 6, "remplacement, pas d'ajout");
    // Nouvelle scène : ajoutée à la fin.
    e.app.save_scene(scene_dto("Nouvelle")).unwrap();
    assert_eq!(e.app.list_scenes().last().unwrap().name, "Nouvelle");
    // Le fichier a été écrit : un nouveau coeur relit les mêmes scènes.
    let from_disk = SceneFile::new(e.dir.join("profils/p1/scenes.json")).load();
    assert!(from_disk.warning.is_none());
    assert_eq!(from_disk.scenes.len(), 7);
}

#[tokio::test]
async fn save_scene_refuse_les_scenes_invalides_sans_rien_changer() {
    let e = env(Opts::default());
    let before = e.app.list_scenes();
    let mut too_many = scene_dto("Trop");
    too_many.items = (0..51).map(|_| scene_dto("x").items.remove(0)).collect();
    let long_text = SceneDto {
        id: String::new(),
        name: "Texte".into(),
        items: vec![SceneItemDto { kind: ItemKindDto::Text { text: "a".repeat(501) }, transform: TransformDto { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, mirror: false, visible: true }],
        transition: None,
        shortcut: None,
        game_muted: false,
    };
    let nan = SceneDto {
        id: String::new(),
        name: "Nan".into(),
        items: vec![SceneItemDto { kind: ItemKindDto::Screen, transform: TransformDto { x: f64::NAN, y: 0.0, w: 1.0, h: 1.0 }, mirror: false, visible: true }],
        transition: None,
        shortcut: None,
        game_muted: false,
    };
    for bad in [scene_dto(""), scene_dto("   "), too_many, long_text, nan] {
        let err = e.app.save_scene(bad).unwrap_err();
        assert_eq!(err.code, "scene_invalide", "{err}");
        assert!(!err.message.is_empty());
    }
    assert_eq!(e.app.list_scenes(), before);
    assert!(!e.dir.join("profils/p1/scenes.json").exists(), "rien d'écrit sur le disque");
}

#[tokio::test]
async fn save_scene_reapplique_et_signale_la_webcam_absente() {
    let e = env(Opts { webcam: false, ..Opts::default() });
    e.app.apply_scene("Jeu").unwrap();
    let mut s = scene_dto("Jeu");
    s.items.push(SceneItemDto { kind: ItemKindDto::Webcam, transform: TransformDto { x: 0.7, y: 0.7, w: 0.2, h: 0.2 }, mirror: false, visible: true });
    let err = e.app.save_scene(s).unwrap_err();
    assert_eq!(err.code, "webcam_absente");
    // La scène est enregistrée ; la scène à l'antenne ne change pas.
    assert_eq!(e.app.get_status().await.current_scene.as_deref(), Some("Jeu"));
}

#[tokio::test]
async fn les_scenes_enregistrees_survivent_a_un_redemarrage() {
    let e = env(Opts::default());
    e.app.save_scene(scene_dto("Ma scène")).unwrap();
    let e2 = {
        // Même dossier, nouveau coeur.
        let mut deps = AppDeps::new(
            Box::new(FakeEngine::new()),
            FakeTwitch::new(),
            Arc::new(FakeChat { catalog: Mutex::new(Ok(HashMap::new())) }),
            Arc::new(MemoryStore::default()),
            Config { client_id: "cid".into(), channel_login: "c".into() },
            e.dir.join("scenes.json"),
        );
        deps.clock = e.clock.clock();
        AppCore::new(deps)
    };
    assert!(e2.list_scenes().iter().any(|s| s.name == "Ma scène"));
}

#[tokio::test]
async fn fichier_de_scenes_corrompu_retombe_sur_les_defauts_avec_avertissement() {
    let dir = temp_dir();
    let path = dir.join("scenes.json");
    for bad in ["{pas du json", "", r#"{"version":9,"scenes":[]}"#, r#"{"version":1,"scenes":[{"name":"A","items":[]},{"name":"A","items":[]}]}"#] {
        std::fs::write(&path, bad).unwrap();
        let loaded = SceneFile::new(path.clone()).load();
        assert_eq!(loaded.scenes.len(), 6, "{bad}");
        let w = loaded.warning.expect("avertissement");
        assert!(w.contains("illisible"), "{w}");
        let backups: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("scenes.json.illisible-"))
            .collect();
        assert_eq!(backups.len(), 1, "ancien fichier conservé : {backups:?}");
        assert!(!path.exists());
        std::fs::remove_file(dir.join(&backups[0])).unwrap();
    }
    // Et get_status porte l'avertissement.
    std::fs::write(&path, "n'importe quoi").unwrap();
    let mut deps = AppDeps::new(
        Box::new(FakeEngine::new()),
        FakeTwitch::new(),
        Arc::new(FakeChat { catalog: Mutex::new(Ok(HashMap::new())) }),
        Arc::new(MemoryStore::default()),
        Config { client_id: "cid".into(), channel_login: "c".into() },
        path,
    );
    deps.clock = TestClock::new().clock();
    let app = AppCore::new(deps);
    let st = app.get_status().await;
    assert!(st.warning.unwrap().contains("illisible"));
    assert_eq!(app.list_scenes().len(), 6);
}

// ---------------------------------------------------------------------------------------------
// Volume

#[tokio::test]
async fn volumes_par_canal_et_bornes() {
    let e = env(Opts::default());
    assert_eq!(e.app.get_volume(ChannelDto::Mic), 1.0);
    e.app.set_volume(ChannelDto::Mic, 0.25);
    e.app.set_volume(ChannelDto::Desktop, 7.0);
    assert_eq!(e.app.get_volume(ChannelDto::Mic), 0.25);
    assert_eq!(e.app.get_volume(ChannelDto::Desktop), 1.0);
    e.app.set_volume(ChannelDto::Mic, f32::NAN);
    assert_eq!(e.app.get_volume(ChannelDto::Mic), 0.0);
}

// ---------------------------------------------------------------------------------------------
// Diffusion

#[tokio::test]
async fn demarrer_sans_etre_connecte_est_refuse_en_francais() {
    let e = env(Opts { logged_in: false, ..Opts::default() });
    let err = e.app.start_stream().await.unwrap_err();
    assert_eq!(err.code, "non_connecte");
    assert!(err.message.contains("Connexion à Twitch"), "{err}");
    assert_eq!(e.twitch.key_calls.load(Ordering::SeqCst), 0, "aucune clé demandée");
    assert!(e.started.lock().unwrap().is_none());
    assert!(!e.app.get_status().await.streaming);
}

#[tokio::test]
async fn demarrer_sans_chaine_configuree_est_refuse() {
    let e = env(Opts { channel: "  ", ..Opts::default() });
    let err = e.app.start_stream().await.unwrap_err();
    assert_eq!(err.code, "chaine_absente");
    assert_eq!(e.twitch.key_calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn demarrer_construit_la_bonne_configuration_de_diffusion() {
    let e = env(Opts::default());
    e.app.start_stream().await.unwrap();
    let cfg = e.started.lock().unwrap().clone().expect("moteur démarré");
    assert_eq!(cfg.rtmp_url, "rtmps://ingest.global-contribute.live-video.net/app");
    assert_eq!(cfg.rtmp_url, DEFAULT_INGEST_URL);
    assert_eq!(cfg.stream_key, SECRET_KEY);
    assert_eq!(cfg.bitrate_kbps, 6000);
    assert!(cfg.validate().is_ok());
    assert!(e.app.get_status().await.streaming);
    assert!(e.app.is_streaming());
    // Le jeton et l'identifiant de l'utilisateur ont été remis au client Twitch.
    let sessions = e.twitch.sessions.lock().unwrap().clone();
    assert!(sessions.contains(&(ACCESS.to_string(), "777".to_string())), "{sessions:?}");
    // Un second démarrage est refusé sans redemander la clé.
    let calls = e.twitch.key_calls.load(Ordering::SeqCst);
    let err = e.app.start_stream().await.unwrap_err();
    assert_eq!(err.code, "deja_en_cours");
    assert_eq!(e.twitch.key_calls.load(Ordering::SeqCst), calls);
    e.app.stop_stream();
    assert!(!e.app.get_status().await.streaming);
    assert!(!e.app.is_streaming());
    e.app.start_stream().await.expect("redémarrage possible");
}

#[tokio::test]
async fn erreurs_de_cle_de_diffusion_donnent_des_messages_sobres() {
    for (twitch_err, code) in [
        (TwitchError::RateLimited { retry_after_secs: 9 }, "limite_twitch"),
        (TwitchError::Other(format!("HTTP 500 : corps brut {SECRET_KEY}")), "twitch"),
    ] {
        let e = env(Opts::default());
        *e.twitch.key_error.lock().unwrap() = Some(twitch_err);
        let err = e.app.start_stream().await.unwrap_err();
        assert_eq!(err.code, code);
        assert!(!err.message.contains("HTTP"), "{err}");
        assert!(!err.message.contains("SECRET"), "{err}");
        assert!(!e.app.get_status().await.streaming);
    }
}

#[tokio::test]
async fn erreur_du_moteur_au_demarrage_ne_laisse_aucune_diffusion_et_ne_fuit_pas_la_cle() {
    let leaky = EngineError::Backend(format!("échec de connexion rtmps://x/app/{SECRET_KEY}"));
    let e = env(Opts { fail_start: Some(leaky), ..Opts::default() });
    let err = e.app.start_stream().await.unwrap_err();
    assert_eq!(err.code, "moteur");
    assert!(!err.message.contains(SECRET_KEY), "{err}");
    assert!(!e.app.get_status().await.streaming);
    assert_eq!(e.app.get_stats().uptime_secs, 0);
}

#[tokio::test]
async fn la_cle_de_diffusion_n_apparait_dans_aucune_sortie_de_l_interface() {
    let e = env(Opts::default());
    e.app.start_stream().await.unwrap();
    let mut seen = vec![];
    seen.push(serde_json::to_string(&e.app.get_status().await).unwrap());
    seen.push(serde_json::to_string(&e.app.get_stats()).unwrap());
    seen.push(serde_json::to_string(&e.app.list_scenes()).unwrap());
    seen.push(format!("{:?}", e.app.get_status().await));
    seen.push(format!("{:?}", e.app.get_stats()));
    // Erreurs de toutes sortes : démarrage double, scène inconnue, webcam.
    for r in [e.app.start_stream().await.map(|_| ()), e.app.apply_scene("zzz")] {
        let err = r.unwrap_err();
        seen.push(format!("{err:?} {err} {}", serde_json::to_string(&err).unwrap()));
    }
    // Les structures Twitch et moteur masquent la clé.
    let key = StreamKey::new(SECRET_KEY.into());
    seen.push(format!("{key:?}"));
    seen.push(format!(
        "{:?}",
        StreamConfig { rtmp_url: DEFAULT_INGEST_URL.into(), stream_key: SECRET_KEY.into(), bitrate_kbps: 6000 }
    ));
    for s in &seen {
        assert!(!s.contains("SECRET"), "fuite dans : {s}");
        assert!(!s.contains(ACCESS) && !s.contains(REFRESH), "fuite du jeton dans : {s}");
    }
}

// ---------------------------------------------------------------------------------------------
// Statistiques

#[tokio::test]
async fn get_stats_uptime_et_mesures_du_moteur() {
    let e = env(Opts::default());
    let idle = e.app.get_stats();
    assert_eq!(idle.uptime_secs, 0);
    assert_eq!(idle.viewers, None);
    assert_eq!(idle.engine.bitrate_kbps, 0);
    e.app.start_stream().await.unwrap();
    e.clock.advance(Duration::from_secs(125));
    let s = e.app.get_stats();
    assert_eq!(s.uptime_secs, 125);
    assert_eq!(s.engine.bitrate_kbps, 6000);
    assert_eq!(s.engine.fps, Some(60.0));
    e.app.stop_stream();
    assert_eq!(e.app.get_stats().uptime_secs, 0);
}

#[tokio::test]
async fn spectateurs_mis_en_cache_none_si_inconnu_ou_en_erreur() {
    let e = env(Opts::default());
    e.app.start_stream().await.unwrap();
    assert_eq!(e.app.get_stats().viewers, None, "pas encore interrogé");
    *e.twitch.viewers.lock().unwrap() = Some(Ok(Some(87)));
    e.app.refresh_viewers().await;
    assert_eq!(e.app.get_stats().viewers, Some(87));
    // La valeur est lue dans le cache : get_stats ne fait aucun appel réseau.
    let n = e.twitch.viewer_calls.load(Ordering::SeqCst);
    e.app.get_stats();
    e.app.get_stats();
    assert_eq!(e.twitch.viewer_calls.load(Ordering::SeqCst), n);
    // Échec : la valeur redevient inconnue (pas de chiffre périmé).
    *e.twitch.viewers.lock().unwrap() = Some(Err(TwitchError::Other("panne".into())));
    e.app.refresh_viewers().await;
    assert_eq!(e.app.get_stats().viewers, None);
    *e.twitch.viewers.lock().unwrap() = Some(Err(TwitchError::RateLimited { retry_after_secs: 3 }));
    e.app.refresh_viewers().await;
    assert_eq!(e.app.get_stats().viewers, None);
    // Chaîne hors ligne : inconnu, distinct de zéro.
    *e.twitch.viewers.lock().unwrap() = Some(Ok(None));
    e.app.refresh_viewers().await;
    assert_eq!(e.app.get_stats().viewers, None);
    *e.twitch.viewers.lock().unwrap() = Some(Ok(Some(0)));
    e.app.refresh_viewers().await;
    assert_eq!(e.app.get_stats().viewers, Some(0));
    // Plus de diffusion : inconnu.
    e.app.stop_stream();
    assert_eq!(e.app.get_stats().viewers, None);
}

#[tokio::test]
async fn refresh_viewers_n_interroge_pas_twitch_hors_diffusion_ou_hors_connexion() {
    let e = env(Opts::default());
    e.app.refresh_viewers().await;
    assert_eq!(e.twitch.viewer_calls.load(Ordering::SeqCst), 0);
    let e = env(Opts { logged_in: false, ..Opts::default() });
    e.app.refresh_viewers().await;
    assert_eq!(e.twitch.viewer_calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn la_tache_de_fond_interroge_les_spectateurs_a_intervalle_regulier() {
    let e = env(Opts::default());
    *e.twitch.viewers.lock().unwrap() = Some(Ok(Some(12)));
    e.app.start_stream().await.unwrap();
    let handle = e.app.spawn_viewer_poll(Duration::from_millis(20));
    tokio::time::timeout(Duration::from_secs(5), async {
        while e.app.get_stats().viewers != Some(12) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("spectateurs relevés par la tâche de fond");
    handle.abort();
}

// ---------------------------------------------------------------------------------------------
// Jeton et connexion

async fn auth_server(refresh_status: u16) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/device"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "device_code": "DEVICESECRET", "user_code": "ABCD-EFGH",
            "verification_uri": "https://www.twitch.tv/activate", "interval": 5, "expires_in": 600
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("grant_type=refresh_token"))
        .respond_with(if refresh_status == 200 {
            ResponseTemplate::new(200).set_body_json(json!({
                "access_token": "NEWACCESS", "refresh_token": "NEWREFRESH", "expires_in": 14400
            }))
        } else {
            ResponseTemplate::new(refresh_status).set_body_json(json!({"status": refresh_status, "message": "Invalid refresh token"}))
        })
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn jeton_proche_de_l_expiration_est_renouvele_avant_l_appel() {
    let server = auth_server(200).await;
    let e = env(Opts { auth_url: server.uri(), expires_in: Duration::from_secs(60), ..Opts::default() });
    e.app.start_stream().await.unwrap();
    let stored = e.store.load_token().unwrap().unwrap();
    assert_eq!(stored.access_token, "NEWACCESS");
    let sessions = e.twitch.sessions.lock().unwrap().clone();
    assert!(sessions.iter().any(|(a, _)| a == "NEWACCESS"), "{sessions:?}");
    assert!(!sessions.iter().any(|(a, _)| a == ACCESS), "l'ancien jeton n'est pas réutilisé");
}

#[tokio::test]
async fn jeton_valide_n_est_pas_renouvele() {
    let server = auth_server(200).await;
    let e = env(Opts { auth_url: server.uri(), ..Opts::default() });
    assert!(e.app.get_status().await.logged_in);
    assert_eq!(server.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn get_status_apres_renouvellement_refuse_donne_non_connecte() {
    let server = auth_server(400).await;
    let e = env(Opts { auth_url: server.uri(), expires_in: Duration::from_secs(30), ..Opts::default() });
    let st = e.app.get_status().await;
    assert!(!st.logged_in);
    let err = e.app.start_stream().await.unwrap_err();
    assert_eq!(err.code, "non_connecte");
    assert!(!err.message.contains("REFRESH"));
    // L'ancien jeton n'est pas effacé en silence (c'est la reconnexion qui le remplace).
    assert!(e.store.load_token().unwrap().is_some());
}

#[tokio::test]
async fn get_status_sans_jeton_donne_non_connecte() {
    let e = env(Opts { logged_in: false, ..Opts::default() });
    assert!(!e.app.get_status().await.logged_in);
}

#[tokio::test]
async fn panne_reseau_au_renouvellement_ne_deconnecte_pas() {
    // Le serveur d'authentification est injoignable : on garde l'état connecté.
    let e = env(Opts { expires_in: Duration::from_secs(30), ..Opts::default() });
    assert!(e.app.get_status().await.logged_in);
    let err = e.app.start_stream().await.unwrap_err();
    assert_eq!(err.code, "reseau");
}

#[tokio::test]
async fn jeton_refuse_par_twitch_a_la_resolution_de_l_utilisateur_donne_non_connecte() {
    let e = env(Opts::default());
    *e.twitch.user.lock().unwrap() = None;
    assert!(!e.app.get_status().await.logged_in);
}

#[tokio::test]
async fn connexion_complete_par_code_d_appareil() {
    let server = auth_server(200).await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("device_code=DEVICESECRET"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"status":400,"message":"authorization_pending"})))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    let e = env(Opts { auth_url: server.uri(), logged_in: false, ..Opts::default() });
    let dc = e.app.login_start().await.unwrap();
    assert_eq!(dc.user_code, "ABCD-EFGH");
    assert_eq!(dc.verification_uri, "https://www.twitch.tv/activate");
    let json = serde_json::to_string(&dc).unwrap();
    assert!(!json.contains("DEVICESECRET"), "le code d'appareil ne sort pas du coeur");
    // Interrogation trop tôt : réponse « en attente » sans appel réseau.
    let before = server.received_requests().await.unwrap().len();
    assert_eq!(e.app.login_poll().await.unwrap().state, LoginState::Pending);
    assert_eq!(server.received_requests().await.unwrap().len(), before);
    // Après l'intervalle : première réponse d'attente, puis l'autorisation.
    e.clock.advance(Duration::from_secs(6));
    assert_eq!(e.app.login_poll().await.unwrap().state, LoginState::Pending);
    assert!(!e.app.get_status().await.logged_in);
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("device_code=DEVICESECRET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "GRANTED", "refresh_token": "GRANTEDREFRESH", "expires_in": 14400
        })))
        .with_priority(1)
        .mount(&server)
        .await;
    e.clock.advance(Duration::from_secs(6));
    assert_eq!(e.app.login_poll().await.unwrap().state, LoginState::Done);
    assert_eq!(e.store.load_token().unwrap().unwrap().access_token, "GRANTED");
    assert!(e.app.get_status().await.logged_in);
    let sessions = e.twitch.sessions.lock().unwrap().clone();
    assert!(sessions.contains(&("GRANTED".to_string(), "777".to_string())), "{sessions:?}");
    // Plus de connexion en cours.
    assert_eq!(e.app.login_poll().await.unwrap().state, LoginState::Expired);
}

#[tokio::test]
async fn connexion_refusee_ou_expiree() {
    for (body, expected) in [
        (json!({"status":400,"message":"access_denied"}), LoginState::Denied),
        (json!({"status":400,"message":"expired_token"}), LoginState::Expired),
    ] {
        let server = auth_server(200).await;
        Mock::given(method("POST"))
            .and(path("/oauth2/token"))
            .and(body_string_contains("device_code="))
            .respond_with(ResponseTemplate::new(400).set_body_json(body))
            .with_priority(1)
            .mount(&server)
            .await;
        let e = env(Opts { auth_url: server.uri(), logged_in: false, ..Opts::default() });
        e.app.login_start().await.unwrap();
        e.clock.advance(Duration::from_secs(6));
        assert_eq!(e.app.login_poll().await.unwrap().state, expected);
        assert!(e.store.load_token().unwrap().is_none());
        assert_eq!(e.app.login_poll().await.unwrap().state, LoginState::Expired, "plus rien à interroger");
    }
}

#[tokio::test]
async fn code_d_appareil_expire_localement_sans_appel_reseau() {
    let server = auth_server(200).await;
    let e = env(Opts { auth_url: server.uri(), logged_in: false, ..Opts::default() });
    e.app.login_start().await.unwrap();
    e.clock.advance(Duration::from_secs(601));
    let n = server.received_requests().await.unwrap().len();
    assert_eq!(e.app.login_poll().await.unwrap().state, LoginState::Expired);
    assert_eq!(server.received_requests().await.unwrap().len(), n);
}

#[tokio::test]
async fn connexion_avec_un_autre_compte_que_la_chaine_configuree_est_refusee() {
    let server = auth_server(200).await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("device_code="))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "GRANTED", "refresh_token": "GR", "expires_in": 14400
        })))
        .with_priority(1)
        .mount(&server)
        .await;
    let e = env(Opts { auth_url: server.uri(), logged_in: false, channel: "autrecanal", ..Opts::default() });
    e.app.login_start().await.unwrap();
    e.clock.advance(Duration::from_secs(6));
    let err = e.app.login_poll().await.unwrap_err();
    assert_eq!(err.code, "compte_different");
    assert!(err.message.contains("moncanal") && err.message.contains("autrecanal"), "{err}");
    assert!(e.store.load_token().unwrap().is_none(), "le jeton du mauvais compte est effacé");
    assert!(!e.app.get_status().await.logged_in);
}

#[tokio::test]
async fn login_start_sans_identifiant_client_ou_serveur_injoignable() {
    let e = env(Opts { logged_in: false, ..Opts::default() });
    let err = e.app.login_start().await.unwrap_err();
    assert_eq!(err.code, "reseau");
    assert!(!err.message.contains("127.0.0.1"), "{err}");
}

// ---------------------------------------------------------------------------------------------
// Tchat

async fn http_get(addr: std::net::SocketAddr, path_and_query: &str) -> (u16, String) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    s.write_all(format!("GET {path_and_query} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).await.unwrap();
    let text = String::from_utf8_lossy(&buf).into_owned();
    let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, text)
}

fn addr_of(url: &str) -> std::net::SocketAddr {
    let rest = url.strip_prefix("http://").unwrap();
    rest.split('/').next().unwrap().parse().unwrap()
}

#[tokio::test]
async fn le_tchat_est_servi_avec_jeton_et_le_jumelage_est_fourni() {
    let e = env(Opts::default());
    assert_eq!(e.app.chat_pairing().unwrap_err().code, "tchat_inactif");
    let p = e.app.start_chat().await.unwrap();
    assert!(p.url.starts_with("http://127.0.0.1:"), "{}", p.url);
    assert!(p.qr_svg.starts_with("<?xml") || p.qr_svg.contains("<svg"), "{}", &p.qr_svg[..40.min(p.qr_svg.len())]);
    let (base, query) = p.url.split_once("/?t=").unwrap();
    assert_eq!(query.len(), 32);
    let _ = base;
    let addr = addr_of(&p.url);
    let (status, _) = http_get(addr, &format!("/?t={query}")).await;
    assert_eq!(status, 200);
    let (status, _) = http_get(addr, "/").await;
    assert_eq!(status, 401);
    let (status, _) = http_get(addr, "/?t=mauvais").await;
    assert_eq!(status, 401);
    // Idempotent : même jumelage, même jeton, pas de second serveur.
    let again = e.app.start_chat().await.unwrap();
    assert_eq!(again, p);
    assert_eq!(e.app.chat_pairing().unwrap(), p);
}

#[tokio::test]
async fn le_jeton_de_jumelage_change_a_chaque_lancement() {
    let a = env(Opts::default()).app.start_chat().await.unwrap();
    let b = env(Opts::default()).app.start_chat().await.unwrap();
    assert_ne!(a.url.split("?t=").nth(1), b.url.split("?t=").nth(1));
}

#[tokio::test]
async fn le_catalogue_de_badges_est_charge_et_son_echec_n_est_pas_fatal() {
    let mut deps_env = env(Opts::default());
    // Succès : la route /badges sert le catalogue.
    let chat = Arc::new(FakeChat {
        catalog: Mutex::new(Ok(HashMap::from([("moderator/1".to_string(), "https://static-cdn.jtvnw.net/b".to_string())]))),
    });
    let mut deps = AppDeps::new(
        Box::new(FakeEngine::new()),
        deps_env.twitch.clone(),
        chat,
        deps_env.store.clone(),
        Config { client_id: "cid".into(), channel_login: "moncanal".into() },
        deps_env.dir.join("s2.json"),
    );
    deps.clock = deps_env.clock.clock();
    deps.settings.chat_host = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
    deps.settings.chat_port = 0;
    let app = AppCore::new(deps);
    let p = app.start_chat().await.unwrap();
    let t = p.url.split("?t=").nth(1).unwrap().to_string();
    let (status, body) = http_get(addr_of(&p.url), &format!("/badges?t={t}")).await;
    assert_eq!(status, 200);
    assert!(body.contains("moderator/1"), "{body}");

    // Échec : catalogue vide, le tchat démarre quand même.
    let chat = Arc::new(FakeChat { catalog: Mutex::new(Err(TwitchError::Other("panne".into()))) });
    let mut deps = AppDeps::new(
        Box::new(FakeEngine::new()),
        deps_env.twitch.clone(),
        chat,
        deps_env.store.clone(),
        Config { client_id: "cid".into(), channel_login: "moncanal".into() },
        deps_env.dir.join("s3.json"),
    );
    deps.clock = deps_env.clock.clock();
    deps.settings.chat_host = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
    deps.settings.chat_port = 0;
    deps_env.app = Arc::new(AppCore::new(deps));
    let p = deps_env.app.start_chat().await.unwrap();
    let t = p.url.split("?t=").nth(1).unwrap().to_string();
    let (status, body) = http_get(addr_of(&p.url), &format!("/badges?t={t}")).await;
    assert_eq!(status, 200);
    assert!(body.ends_with("{}"), "{body}");
}

#[tokio::test]
async fn le_tchat_exige_la_connexion_et_un_port_libre() {
    let e = env(Opts { logged_in: false, ..Opts::default() });
    assert_eq!(e.app.start_chat().await.unwrap_err().code, "non_connecte");
    // Port déjà pris : erreur française, pas de panique.
    let busy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = busy.local_addr().unwrap().port();
    let e = env(Opts::default());
    let mut deps = AppDeps::new(
        Box::new(FakeEngine::new()),
        e.twitch.clone(),
        Arc::new(FakeChat { catalog: Mutex::new(Ok(HashMap::new())) }),
        e.store.clone(),
        Config { client_id: "cid".into(), channel_login: "moncanal".into() },
        e.dir.join("s4.json"),
    );
    deps.clock = e.clock.clock();
    deps.settings.chat_host = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
    deps.settings.chat_port = port;
    let app = AppCore::new(deps);
    let err = app.start_chat().await.unwrap_err();
    assert_eq!(err.code, "tchat_port");
    assert!(err.message.contains(&port.to_string()), "{err}");
}

#[test]
fn adresse_du_reseau_local_est_ecartee_si_inutilisable() {
    use std::net::Ipv6Addr;
    use studio_app::net::usable;
    assert_eq!(usable("192.168.1.20".parse().unwrap()), Some("192.168.1.20".parse().unwrap()));
    for bad in ["0.0.0.0", "127.0.0.1", "169.254.3.4", "::", "::1", "fe80::1"] {
        assert_eq!(usable(bad.parse().unwrap()), None, "{bad}");
    }
    assert!(usable(IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1))).is_some());
    // Dans cet environnement il peut ne pas y avoir de réseau : seule l'absence de panique compte.
    let _ = lan_address();
}

// ---------------------------------------------------------------------------------------------
// Concurrence

#[tokio::test]
async fn deux_commandes_simultanees_ne_se_bloquent_pas() {
    let e = env(Opts::default());
    *e.twitch.key_delay.lock().unwrap() = Duration::from_millis(300);
    let a = e.app.clone();
    let start = tokio::spawn(async move { a.start_stream().await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    // Pendant que la clé est demandée (attente réseau), les autres commandes répondent.
    let res = tokio::time::timeout(Duration::from_secs(2), async {
        e.app.apply_scene("Jeu").unwrap();
        e.app.set_volume(ChannelDto::Mic, 0.5);
        let st = e.app.get_status().await;
        let _ = e.app.get_stats();
        (st.streaming, e.app.list_scenes().len())
    })
    .await
    .expect("aucun blocage pendant start_stream");
    assert_eq!(res, (false, 6));
    tokio::time::timeout(Duration::from_secs(5), start).await.expect("fin de start_stream").unwrap().unwrap();
    assert!(e.app.get_status().await.streaming);

    // Deux démarrages simultanés : un seul réussit, l'autre est refusé proprement.
    e.app.stop_stream();
    let (a, b) = (e.app.clone(), e.app.clone());
    let r = tokio::time::timeout(Duration::from_secs(5), async move {
        tokio::join!(a.start_stream(), b.start_stream())
    })
    .await
    .expect("pas d'interblocage");
    let oks = [r.0.is_ok(), r.1.is_ok()].iter().filter(|x| **x).count();
    assert_eq!(oks, 1, "{r:?}");
}

// ---------------------------------------------------------------------------------------------
// Corrections du tour 1 : arrêt pendant le démarrage, 401, interrogation annulée, etc.

#[tokio::test]
async fn arret_pendant_le_demarrage_annule_sans_jamais_lancer_le_moteur() {
    let e = env(Opts::default());
    *e.twitch.key_delay.lock().unwrap() = Duration::from_millis(300);
    let a = e.app.clone();
    let start = tokio::spawn(async move { a.start_stream().await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    e.app.stop_stream();
    let err = tokio::time::timeout(Duration::from_secs(5), start).await.unwrap().unwrap().unwrap_err();
    assert_eq!(err.code, "demarrage_annule");
    assert_eq!(e.starts.load(Ordering::SeqCst), 0, "le moteur n'a jamais démarré");
    let st = e.app.get_status().await;
    assert!(!st.streaming);
    assert_eq!(e.app.get_stats().uptime_secs, 0);
    // État cohérent : un nouveau démarrage réussit.
    *e.twitch.key_delay.lock().unwrap() = Duration::ZERO;
    e.app.start_stream().await.unwrap();
    assert!(e.app.get_status().await.streaming);
    assert_eq!(e.starts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn deux_demarrages_simultanes_lancent_le_moteur_une_seule_fois() {
    let e = env(Opts::default());
    *e.twitch.key_delay.lock().unwrap() = Duration::from_millis(200);
    let (a, b) = (e.app.clone(), e.app.clone());
    let (ra, rb) = tokio::time::timeout(Duration::from_secs(5), async move {
        tokio::join!(a.start_stream(), b.start_stream())
    })
    .await
    .unwrap();
    let errs: Vec<_> = [ra, rb].into_iter().filter_map(Result::err).collect();
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].code, "demarrage_en_cours");
    assert!(errs[0].message.contains("déjà en cours"));
    assert_eq!(e.starts.load(Ordering::SeqCst), 1);
    assert!(e.app.get_status().await.streaming);
    // Le démarrage perdant n'a pas remis la phase à zéro.
    e.clock.advance(Duration::from_secs(10));
    assert_eq!(e.app.get_stats().uptime_secs, 10);
}

#[tokio::test]
async fn echec_apres_la_cle_laisse_l_etat_au_repos() {
    let e = env(Opts { fail_start: Some(EngineError::Backend("boum".into())), ..Opts::default() });
    assert_eq!(e.app.start_stream().await.unwrap_err().code, "moteur");
    assert_eq!(e.app.start_stream().await.unwrap_err().code, "moteur", "plus de démarrage fantôme");
    assert!(!e.app.get_status().await.streaming);
}

#[tokio::test]
async fn cle_refusee_401_apres_renouvellement_efface_la_connexion() {
    let server = auth_server(200).await;
    let e = env(Opts { auth_url: server.uri(), ..Opts::default() });
    e.twitch.key_unauthorized.store(usize::MAX, Ordering::SeqCst);
    let err = e.app.start_stream().await.unwrap_err();
    assert_eq!(err.code, "non_connecte");
    assert!(err.message.contains("Connexion à Twitch"), "{err}");
    assert!(e.store.load_token().unwrap().is_none(), "jeton effacé");
    assert!(!e.app.get_status().await.logged_in);
    assert_eq!(e.starts.load(Ordering::SeqCst), 0);
    assert_eq!(e.twitch.sessions.lock().unwrap().last(), Some(&(String::new(), String::new())));
}

#[tokio::test]
async fn cle_refusee_avec_renouvellement_rejete_efface_la_connexion() {
    let server = auth_server(400).await;
    let e = env(Opts { auth_url: server.uri(), ..Opts::default() });
    e.twitch.key_unauthorized.store(1, Ordering::SeqCst);
    assert_eq!(e.app.start_stream().await.unwrap_err().code, "non_connecte");
    assert!(e.store.load_token().unwrap().is_none());
    assert!(!e.app.get_status().await.logged_in);
}

#[tokio::test]
async fn un_refus_suivi_d_un_renouvellement_reussi_continue_normalement() {
    let server = auth_server(200).await;
    let e = env(Opts { auth_url: server.uri(), ..Opts::default() });
    e.twitch.key_unauthorized.store(1, Ordering::SeqCst);
    e.app.start_stream().await.unwrap();
    assert_eq!(e.store.load_token().unwrap().unwrap().access_token, "NEWACCESS");
    assert!(e.twitch.sessions.lock().unwrap().iter().any(|(a, u)| a == "NEWACCESS" && u == "777"));
    assert!(e.app.get_status().await.streaming);
    assert_eq!(e.starts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn interrogation_de_connexion_annulee_ne_bloque_pas_les_suivantes() {
    let server = auth_server(200).await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("device_code=DEVICESECRET"))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_json(json!({"status":400,"message":"authorization_pending"}))
                .set_delay(Duration::from_millis(400)),
        )
        .with_priority(1)
        .mount(&server)
        .await;
    let e = env(Opts { auth_url: server.uri(), logged_in: false, ..Opts::default() });
    e.app.login_start().await.unwrap();
    e.clock.advance(Duration::from_secs(6));
    // Première interrogation abandonnée en cours de route (annulation de la commande).
    let cancelled = tokio::time::timeout(Duration::from_millis(100), e.app.login_poll()).await;
    assert!(cancelled.is_err(), "interrogation encore en cours");
    // La suivante interroge vraiment Twitch au lieu de répondre « en attente » pour toujours.
    let r = tokio::time::timeout(Duration::from_secs(5), e.app.login_poll()).await.unwrap().unwrap();
    assert_eq!(r.state, LoginState::Pending);
    let token_polls = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| String::from_utf8_lossy(&r.body).contains("device_code=DEVICESECRET"))
        .count();
    assert_eq!(token_polls, 2);
}

#[tokio::test]
async fn compte_refuse_ne_touche_ni_a_l_ancien_jeton_ni_a_la_session_precedente() {
    let server = auth_server(200).await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("device_code="))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "INTRUS", "refresh_token": "IR", "expires_in": 14400
        })))
        .with_priority(1)
        .mount(&server)
        .await;
    let e = env(Opts { auth_url: server.uri(), channel: "autrecanal", ..Opts::default() });
    assert!(e.app.get_status().await.logged_in, "session en place (jeton ACCESS, utilisateur 777)");
    e.app.login_start().await.unwrap();
    e.clock.advance(Duration::from_secs(6));
    assert_eq!(e.app.login_poll().await.unwrap_err().code, "compte_different");
    assert_eq!(e.store.load_token().unwrap().unwrap().access_token, ACCESS, "jeton refusé jamais enregistré");
    let sessions = e.twitch.sessions.lock().unwrap().clone();
    assert_eq!(sessions.last(), Some(&(ACCESS.to_string(), "777".to_string())), "{sessions:?}");
}

#[tokio::test]
async fn un_arret_pendant_l_interrogation_des_spectateurs_ne_laisse_pas_de_chiffre_perime() {
    let e = env(Opts::default());
    e.app.start_stream().await.unwrap();
    *e.twitch.viewers.lock().unwrap() = Some(Ok(Some(55)));
    *e.twitch.viewer_delay.lock().unwrap() = Duration::from_millis(300);
    let a = e.app.clone();
    let poll = tokio::spawn(async move { a.refresh_viewers().await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    e.app.stop_stream();
    e.clock.advance(Duration::from_secs(1));
    e.app.start_stream().await.unwrap();
    poll.await.unwrap();
    assert_eq!(e.app.get_stats().viewers, None);
}

#[tokio::test]
async fn les_noms_de_scene_sont_rognes_et_comparés_rognes() {
    let e = env(Opts::default());
    e.app.save_scene(scene_dto("Jeu ")).unwrap();
    let names: Vec<String> = e.app.list_scenes().into_iter().map(|s| s.name).collect();
    assert_eq!(names.iter().filter(|n| n.as_str() == "Jeu").count(), 1);
    assert_eq!(names.len(), 6, "« Jeu  » remplace « Jeu », pas de doublon");
    assert!(names.iter().all(|n| n == n.trim()));
    let two = [
        studio_core::scene::Scene { id: String::new(), name: "A".into(), items: vec![], transition: None, shortcut: None, game_muted: false },
        studio_core::scene::Scene { id: String::new(), name: "A ".into(), items: vec![], transition: None, shortcut: None, game_muted: false },
    ];
    assert!(validate_scene_list(&two).is_err());
}

#[tokio::test]
async fn sauvegardes_horodatees_et_erreur_d_acces_sans_deplacement() {
    let dir = temp_dir();
    let path = dir.join("scenes.json");
    // Deux corruptions de suite : deux sauvegardes distinctes.
    for text in ["premier", "second"] {
        std::fs::write(&path, text).unwrap();
        assert!(SceneFile::new(path.clone()).load().warning.is_some());
    }
    let mut contents: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .collect();
    contents.sort();
    assert_eq!(contents, ["premier", "second"]);
    // Erreur d'accès (un dossier à la place du fichier) : rien n'est déplacé.
    let dir2 = temp_dir();
    let p2 = dir2.join("scenes.json");
    std::fs::create_dir(&p2).unwrap();
    let loaded = SceneFile::new(p2.clone()).load();
    assert!(loaded.warning.unwrap().contains("conservé"));
    assert!(p2.is_dir());
    assert_eq!(std::fs::read_dir(&dir2).unwrap().count(), 1);
}

async fn login_start_avec_statut(status: u16) -> (String, String) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/device"))
        .respond_with(ResponseTemplate::new(status).set_body_string("corps secret DEVICESECRET"))
        .mount(&server)
        .await;
    let e = env(Opts { auth_url: server.uri(), logged_in: false, ..Opts::default() });
    let err = e.app.login_start().await.unwrap_err();
    (err.code.to_string(), err.message.to_string())
}

#[tokio::test]
async fn connexion_identifiant_client_refuse_est_explique() {
    for status in [400, 401] {
        let (code, message) = login_start_avec_statut(status).await;
        assert_eq!(code, "client_refuse");
        assert_eq!(
            message,
            "Identifiant client refusé par Twitch : vérifiez-le et que l'application est de type Public."
        );
        assert!(!message.contains("DEVICESECRET"));
    }
}

#[tokio::test]
async fn connexion_erreur_serveur_et_reseau_restent_distinctes() {
    let (code, message) = login_start_avec_statut(500).await;
    assert_eq!(code, "twitch");
    assert!(message.contains("de façon inattendue"));
    let e = env(Opts { auth_url: "http://127.0.0.1:1".into(), logged_in: false, ..Opts::default() });
    let err = e.app.login_start().await.unwrap_err();
    assert_eq!(err.code.to_string(), "reseau");
}

#[tokio::test]
async fn les_sources_qui_ne_produisent_rien_sont_signalees_dans_l_etat() {
    let e = env(Opts {
        issues: vec!["Aucune webcam n'a été trouvée : branchez la caméra.".into(), "Aucun micro n'a été trouvé : branchez-en un.".into()],
        ..Opts::default()
    });
    let w = e.app.get_status().await.warning.expect("avertissement");
    assert!(w.contains("Aucune webcam") && w.contains("Aucun micro"), "{w}");
    assert!(env(Opts::default()).app.get_status().await.warning.is_none());
}

#[tokio::test]
async fn le_choix_de_camera_est_valide_enregistre_et_retire() {
    let e = env(Opts::default());
    let w = e.app.list_webcams();
    assert_eq!(w.selected, None);
    assert!(w.devices.iter().any(|d| d.contains("virtuelle")), "{:?}", w.devices);
    e.app.set_webcam(Some("  Facecam corrigée (Caméra virtuelle Windows)  ".into())).unwrap();
    let w = e.app.list_webcams();
    assert_eq!(w.selected.as_deref(), Some("Facecam corrigée (Caméra virtuelle Windows)"));
    let saved = std::fs::read_to_string(e.dir.join("profils/p1/webcam.json")).expect("choix enregistré à côté des scènes");
    assert!(saved.contains("virtuelle"), "{saved}");
    let json = serde_json::to_string(&w).unwrap();
    assert!(json.contains("\"selected\""), "{json}");
    // Nom invalide : refusé, choix inchangé.
    assert!(e.app.set_webcam(Some("a\nb".into())).is_err());
    assert!(e.app.set_webcam(Some("x".repeat(201))).is_err());
    assert!(e.app.list_webcams().selected.is_some());
    // Automatique : le fichier disparaît.
    e.app.set_webcam(None).unwrap();
    assert_eq!(e.app.list_webcams().selected, None);
    assert!(!e.dir.join("profils/p1/webcam.json").exists());
    e.app.set_webcam(Some("   ".into())).unwrap();
    assert_eq!(e.app.list_webcams().selected, None);
}

#[tokio::test]
async fn la_fenetre_d_apercu_natif_s_attache_se_redimensionne_et_se_retire_sans_toucher_au_direct() {
    let e = env(Opts::default());
    e.app.start_stream().await.unwrap();
    assert!(!e.app.native_preview_active());
    e.app.native_preview_attach(0x1234, 40, 120, 1920, 1080).unwrap();
    assert!(e.app.native_preview_active());
    e.app.native_preview_place(60, 130, 1280, 720, true);
    e.app.native_preview_place(60, 130, 1280, 720, false);
    assert!(e.app.native_preview_active(), "masqué, l'affichage existe encore");
    e.app.native_preview_detach();
    assert!(!e.app.native_preview_active());
    // Un second retrait est sans effet ; le direct n'a jamais été touché.
    e.app.native_preview_detach();
    assert!(e.app.get_status().await.streaming);
}

#[tokio::test]
async fn la_geometrie_de_la_fenetre_d_apercu_est_memorisee_et_relue_sans_croire_le_disque() {
    use studio_app::PreviewWindowDto;
    let e = env(Opts::default());
    assert_eq!(e.app.preview_window_geometry(), None);
    let g = PreviewWindowDto { x: -1920, y: 40, width: 1280, height: 720 };
    e.app.remember_preview_window(g, false);
    assert_eq!(e.app.preview_window_geometry(), Some(g));
    assert!(!e.dir.join("preview_window.json").exists(), "mémoire seulement tant qu'on ne demande pas l'écriture");
    e.app.remember_preview_window(g, true);
    let saved: PreviewWindowDto = serde_json::from_str(&std::fs::read_to_string(e.dir.join("preview_window.json")).unwrap()).unwrap();
    assert_eq!(saved, g);
    // Une taille démesurée ou minuscule est ignorée.
    e.app.remember_preview_window(PreviewWindowDto { x: 0, y: 0, width: 10, height: 10 }, true);
    e.app.remember_preview_window(PreviewWindowDto { x: 0, y: 0, width: 99_999, height: 720 }, true);
    assert_eq!(e.app.preview_window_geometry(), Some(g));
}

#[tokio::test]
async fn le_choix_du_micro_est_valide_enregistre_retire_et_les_virtuels_restent_choisissables() {
    let e = env(Opts::default());
    let m = e.app.list_microphones();
    assert_eq!(m.selected, None);
    assert!(m.devices.iter().any(|d| d.contains("NVIDIA Broadcast")), "{:?}", m.devices);
    e.app.set_microphone(Some("  Microphone (NVIDIA Broadcast) ".into())).unwrap();
    assert_eq!(e.app.list_microphones().selected.as_deref(), Some("Microphone (NVIDIA Broadcast)"));
    let saved = std::fs::read_to_string(e.dir.join("audio.json")).expect("choix enregistré à côté des scènes");
    assert!(saved.contains("\"microphone\"") && saved.contains("Broadcast"), "{saved}");
    assert!(e.app.set_microphone(Some("a\nb".into())).is_err());
    assert!(e.app.set_microphone(Some("x".repeat(201))).is_err());
    assert!(e.app.list_microphones().selected.is_some());
    e.app.set_microphone(None).unwrap();
    assert_eq!(e.app.list_microphones().selected, None);
    assert!(!e.dir.join("audio.json").exists());
}

#[tokio::test]
async fn le_muet_et_les_niveaux_suivent_le_moteur_sans_toucher_au_direct() {
    use studio_app::ChannelDto;
    let e = env(Opts::default());
    e.app.start_stream().await.unwrap();
    let l = e.app.get_levels();
    assert!(l.available && l.mic > 0.0 && !l.mic_muted && !l.desktop_muted);
    e.app.set_muted(ChannelDto::Mic, true);
    let l = e.app.get_levels();
    assert!(l.mic_muted && !l.desktop_muted && l.mic == 0.0 && l.desktop > 0.0);
    let json = serde_json::to_string(&l).unwrap();
    assert!(json.contains("\"micMuted\":true") && json.contains("\"desktopMuted\":false"), "{json}");
    e.app.set_muted(ChannelDto::Mic, false);
    assert!(!e.app.get_levels().mic_muted);
    assert!(e.app.get_status().await.streaming);
}

#[test]
fn miroir_de_la_webcam_se_conserve_et_les_anciens_fichiers_restent_lisibles() {
    let json = r#"{"name":"A","items":[{"kind":{"type":"Webcam"},"transform":{"x":0.0,"y":0.0,"w":0.5,"h":0.5},"mirror":true},{"kind":{"type":"Screen"},"transform":{"x":0.0,"y":0.0,"w":1.0,"h":1.0},"mirror":true},{"kind":{"type":"Webcam"},"transform":{"x":0.5,"y":0.5,"w":0.5,"h":0.5}}]}"#;
    let scene = serde_json::from_str::<SceneDto>(json).unwrap().into_scene().unwrap();
    assert!(scene.items[0].mirror, "miroir conservé sur la webcam");
    assert!(!scene.items[1].mirror, "ignoré hors webcam");
    assert!(!scene.items[2].mirror, "absent : désactivé");
    let back = serde_json::to_string(&SceneDto::from(&scene)).unwrap();
    assert_eq!(back.matches("\"mirror\":true").count(), 1);
    assert_eq!(back.matches("mirror").count(), 1, "omis tant qu'il est désactivé");
}

#[tokio::test]
async fn l_etat_detache_de_l_apercu_est_lu_dans_get_status() {
    let e = env(Opts::default());
    assert!(!e.app.get_status().await.preview_detached, "par défaut : dans le cadre Résultat");
    e.app.set_preview_detached(true);
    let json = serde_json::to_value(e.app.get_status().await).unwrap();
    assert_eq!(json["previewDetached"], serde_json::json!(true), "{json}");
    e.app.set_preview_detached(false);
    assert!(!e.app.get_status().await.preview_detached);
}

#[tokio::test]
async fn couper_le_micro_en_pause_est_desactive_par_defaut_puis_coupe_et_retablit() {
    use studio_app::ChannelDto;
    let e = env(Opts::default());
    assert!(!e.app.get_pause_mute().enabled, "désactivé par défaut");
    e.app.apply_scene("Pause").unwrap();
    assert!(!e.app.get_levels().mic_muted, "option éteinte : le micro n'est pas touché");
    e.app.apply_scene("Jeu").unwrap();

    e.app.set_pause_mute(true).unwrap();
    e.app.apply_scene("Pause").unwrap();
    assert!(e.app.get_levels().mic_muted, "la Pause coupe le micro");
    e.app.apply_scene("Jeu").unwrap();
    assert!(!e.app.get_levels().mic_muted, "quitter la Pause le rétablit");

    // Un micro déjà coupé par l'utilisateur le reste en quittant la Pause.
    e.app.set_muted(ChannelDto::Mic, true);
    e.app.apply_scene("Pause").unwrap();
    e.app.apply_scene("Jeu").unwrap();
    assert!(e.app.get_levels().mic_muted);
    e.app.set_muted(ChannelDto::Mic, false);

    // Le réglage survit à un redémarrage (fichier pause.json à côté de scenes.json).
    assert!(e.dir.join("pause.json").exists());
    e.app.set_pause_mute(false).unwrap();
    assert!(!e.dir.join("pause.json").exists());
}

#[tokio::test]
async fn une_scene_peut_couper_le_son_du_jeu_et_le_retablit_en_la_quittant() {
    use studio_app::ChannelDto;
    let dir = temp_dir();
    let e = env_in(dir.clone(), Opts::default());
    let coupe = || e.app.get_levels().desktop_muted;
    let regler = |nom: &str, game_muted: bool| {
        let scene = e.app.list_scenes().into_iter().find(|s| s.name == nom).unwrap();
        e.app.save_scene(SceneDto { game_muted, ..scene }).unwrap();
    };
    e.app.apply_scene("Pause").unwrap();
    assert!(!coupe(), "par défaut, aucune scène ne coupe le son du jeu");

    // Réglée pendant qu'elle est à l'antenne : effet immédiat, dans les deux sens.
    regler("Pause", true);
    assert!(coupe());
    regler("Pause", false);
    assert!(!coupe());
    // Réglée hors antenne : rien ne bouge avant l'arrivée de la scène.
    regler("Fin", true);
    assert!(!coupe());
    regler("Pause", true);
    e.app.apply_scene("Fin").unwrap();
    assert!(coupe(), "d'une scène qui coupe à une autre, le son reste coupé");
    e.app.apply_scene("Jeu").unwrap();
    assert!(!coupe(), "quitter la scène rétablit le son");

    // Une coupure faite dans le mixeur survit au passage par la scène.
    e.app.set_muted(ChannelDto::Desktop, true);
    e.app.apply_scene("Pause").unwrap();
    e.app.apply_scene("Jeu").unwrap();
    assert!(coupe());
    e.app.set_muted(ChannelDto::Desktop, false);

    // Le mixeur garde la main sur la scène : une autre retouche ne recoupe pas le son, et une coupure manuelle reste.
    e.app.apply_scene("Pause").unwrap();
    e.app.set_muted(ChannelDto::Desktop, false);
    regler("Pause", true);
    assert!(!coupe());
    e.app.set_muted(ChannelDto::Desktop, true);
    e.app.apply_scene("Jeu").unwrap();
    assert!(coupe());

    // L'option est enregistrée avec la scène ; elle n'apparaît dans le fichier que là où elle est activée.
    let fichier = serde_json::to_string(&e.app.list_scenes()).unwrap();
    assert_eq!(fichier.matches("gameMuted").count(), 2, "{fichier}");
    let relu = env_in(dir, Opts::default());
    let noms: Vec<String> = relu.app.list_scenes().into_iter().filter(|s| s.game_muted).map(|s| s.name).collect();
    assert_eq!(noms, ["Pause", "Fin"]);
}

#[tokio::test]
async fn les_themes_sont_listes_avec_leurs_affiches_et_le_catalogue_invalide_est_ignore() {
    let e = env(Opts::default());
    let themes = e.app.list_themes();
    let nocturne = themes.iter().find(|t| t.id == "nocturne").expect("thème livré Nocturne");
    assert_eq!(nocturne.name, "Nocturne");
    for clip in ["starting", "pause", "ending"] {
        assert!(nocturne.posters[clip].starts_with("data:image/jpeg;base64,"), "{clip}");
    }
    // Un dossier sans theme.json (ici `themes/raccourcis`, des images) est ignoré, jamais proposé.
    assert!(themes.iter().all(|t| t.id != "raccourcis"));
    let json = serde_json::to_value(&themes).unwrap();
    assert!(json[0]["posters"].is_object() && json[0]["id"].is_string(), "{}", json.to_string().len());
}

#[tokio::test]
async fn importer_un_fond_l_ajoute_au_catalogue_et_un_refus_ne_change_rien() {
    let e = env(Opts::default());
    let before = e.app.list_themes().len();
    // Une image libre (png minimal) devient un thème personnel listé, avec son affiche.
    let src = e.dir.join("Mon fond.png");
    std::fs::write(&src, [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]).unwrap();
    let imported = e.app.import_background(&src).expect("import d'une image");
    assert_eq!(imported.id, "perso-mon-fond");
    assert!(imported.posters["pause"].starts_with("data:image/png;base64,"));
    let themes = e.app.list_themes();
    assert_eq!(themes.len(), before + 1);
    assert!(themes.iter().any(|t| t.id == "perso-mon-fond"));
    // Un refus rend le message en français et laisse le catalogue tel quel.
    let bad = e.dir.join("notes.txt");
    std::fs::write(&bad, "x").unwrap();
    let err = e.app.import_background(&bad).expect_err("type refusé");
    assert!(err.message.starts_with("Ce type de fichier n'est pas pris en charge."), "{}", err.message);
    assert_eq!(e.app.list_themes().len(), before + 1);
}

#[test]
fn un_fichier_de_scenes_v1_est_migre_et_l_ancien_est_garde() {
    let dir = temp_dir();
    let path = dir.join("scenes.json");
    let v1 = r#"{"version":1,"scenes":[
      {"name":"Démarrage","items":[{"kind":{"type":"Text","text":"Mon titre"},"transform":{"x":0.1,"y":0.1,"w":0.8,"h":0.2}}]},
      {"name":"Jeu","items":[{"kind":{"type":"Screen"},"transform":{"x":0,"y":0,"w":1,"h":1}}]},
      {"name":"Fin","items":[{"kind":{"type":"Text","text":"Au revoir"},"transform":{"x":0.1,"y":0.1,"w":0.8,"h":0.2}}]}]}"#;
    std::fs::write(&path, v1).unwrap();
    let loaded = SceneFile::new(path.clone()).load();
    assert!(loaded.migrated && loaded.warning.is_none());
    let names: Vec<&str> = loaded.scenes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Démarrage", "Jeu", "Pause", "Fin"]);
    assert!(dir.join("scenes.json.avant-v2").exists(), "l'ancien fichier est gardé");
    // Une fois réécrit en version 2, il n'est plus migré : la suppression d'un fond par l'utilisateur tient.
    SceneFile::new(path.clone()).save(&loaded.scenes).unwrap();
    let again = SceneFile::new(path).load();
    assert!(!again.migrated);
    assert_eq!(again.scenes.len(), 4);
}


// ---------------------------------------------------------------------------------------------
// Musique des scènes

fn music_scene(name: &str, file: &str) -> SceneDto {
    SceneDto {
        id: String::new(),
        name: name.into(),
        items: vec![SceneItemDto { kind: ItemKindDto::Music { file: file.into() }, transform: TransformDto { x: 0.3, y: 0.3, w: 0.2, h: 0.2 }, mirror: true, visible: true }],
        transition: None,
        shortcut: None,
        game_muted: false,
    }
}

#[test]
fn l_element_musique_fait_l_aller_retour_sans_boite_ni_miroir() {
    let scene = music_scene("Attente", "boucle chiptune.wav").into_scene().unwrap();
    assert_eq!(scene.items[0].kind, ItemKind::Music { file: "boucle chiptune.wav".into() });
    assert!(!scene.items[0].mirror, "le miroir ne concerne que la webcam");
    let json = serde_json::to_value(SceneDto::from(&scene)).unwrap();
    assert_eq!(json["items"][0]["kind"], json!({ "type": "Music", "file": "boucle chiptune.wav" }));
    let back: SceneDto = serde_json::from_value(json).unwrap();
    assert_eq!(back.into_scene().unwrap(), scene);
}

#[test]
fn une_musique_au_nom_non_simple_ou_a_l_extension_inconnue_est_refusee() {
    for bad in ["", "../secret.wav", "dossier/x.wav", "dossier\\x.wav", "C:x.wav", "x.exe", "x"] {
        assert!(music_scene("S", bad).into_scene().is_err(), "{bad}");
    }
}

#[test]
fn une_scene_a_une_musique_au_plus() {
    let mut dto = music_scene("S", "a.wav");
    dto.items.push(dto.items[0].clone());
    let e = dto.into_scene().unwrap_err().to_string();
    assert!(e.contains("musique"), "{e}");
}

#[test]
fn les_scenes_existantes_restent_lisibles_et_sans_musique() {
    let dtos: Vec<SceneDto> = serde_json::from_str(FIXTURE).unwrap();
    for d in dtos {
        let s = d.into_scene().unwrap();
        assert!(!s.items.iter().any(|i| matches!(i.kind, ItemKind::Music { .. })));
    }
}

#[tokio::test]
async fn list_music_donne_les_fichiers_valides() {
    let e = env(Opts::default());
    let dir = e.dir.join("musiques");
    assert!(!dir.exists());
    assert!(e.app.list_music().is_empty(), "dossier absent : liste vide, sans erreur");
    std::fs::create_dir_all(&dir).unwrap();
    for n in ["b.WAV", "a.mp3", "z.txt", "c.ogg"] {
        std::fs::write(dir.join(n), b"x").unwrap();
    }
    let big = std::fs::File::create(dir.join("gros.flac")).unwrap();
    big.set_len(200 * 1024 * 1024 + 1).unwrap();
    assert_eq!(e.app.list_music(), ["a.mp3", "b.WAV", "c.ogg"]);
}

#[tokio::test]
async fn add_music_ajoute_les_bons_fichiers_et_nomme_les_refuses() {
    let e = env(Opts::default());
    let source = e.dir.join("sons");
    std::fs::create_dir_all(&source).unwrap();
    for n in ["a.mp3", "b.wav", "note.txt"] {
        std::fs::write(source.join(n), n).unwrap();
    }
    e.app.add_music(&[source.join("a.mp3")]).unwrap();
    let err = e.app.add_music(&[source.join("note.txt"), source.join("b.wav")]).unwrap_err();
    assert!(err.message.contains("note.txt") && !err.message.contains("b.wav"), "{}", err.message);
    assert_eq!(e.app.list_music(), ["a.mp3", "b.wav"]);
    assert!(source.join("a.mp3").is_file(), "l'original reste en place");
}

#[tokio::test]
async fn remove_music_retire_le_fichier_et_la_musique_de_la_scene_sauf_si_une_autre_s_en_sert() {
    let e = env(Opts::default());
    let dir = e.dir.join("musiques");
    std::fs::create_dir_all(&dir).unwrap();
    for n in ["a.mp3", "b.mp3"] {
        std::fs::write(dir.join(n), n).unwrap();
    }
    let jeter = |p: &std::path::Path| std::fs::remove_file(p).is_ok();
    let id = |nom: &str| e.app.list_scenes().into_iter().find(|s| s.name == nom).unwrap().id;
    let musique = |nom: &str| e.app.list_scenes().into_iter().find(|s| s.name == nom).unwrap().items.iter().any(|i| matches!(i.kind, ItemKindDto::Music { .. }));
    e.app.save_scene(music_scene("Attente", "a.mp3")).unwrap();
    e.app.save_scene(music_scene("Autre", "a.mp3")).unwrap();
    // Une autre scène s'en sert : refus nommé, rien ne change.
    let err = e.app.remove_music("a.mp3", &id("Attente"), jeter).unwrap_err();
    assert_eq!(err.code, "musique_utilisee");
    assert!(err.message.contains("Autre"), "{}", err.message);
    assert!(musique("Attente") && dir.join("a.mp3").is_file());
    // La Corbeille refuse : la scène garde sa musique.
    e.app.save_scene(music_scene("Autre", "b.mp3")).unwrap();
    assert!(e.app.remove_music("a.mp3", &id("Attente"), |_| false).is_err());
    assert!(musique("Attente"));
    e.app.remove_music("a.mp3", &id("Attente"), jeter).unwrap();
    assert!(!musique("Attente") && musique("Autre"));
    assert_eq!(e.app.list_music(), ["b.mp3"]);
    assert!(e.app.remove_music("../x.mp3", "", jeter).is_err());
}

#[tokio::test]
async fn remove_music_refuse_un_fichier_utilise_par_un_autre_profil() {
    let e = env(Opts::default());
    let dir = e.dir.join("musiques");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.mp3"), b"x").unwrap();
    let premier = e.app.create_profile().await.unwrap().active.unwrap();
    e.app.rename_profile(&premier, "WoW").await.unwrap();
    e.app.save_scene(music_scene("Taverne", "a.mp3")).unwrap();
    e.app.create_profile().await.unwrap();
    let scenes: Vec<String> = e.app.list_scenes().into_iter().filter(|s| s.items.iter().any(|i| matches!(i.kind, ItemKindDto::Music { .. }))).map(|s| s.id).collect();
    assert!(scenes.is_empty(), "le nouveau profil part des scènes livrées : {scenes:?}");
    let err = e.app.remove_music("a.mp3", "", |_| panic!("rien ne doit être supprimé")).unwrap_err();
    assert!(err.message.contains("Taverne") && err.message.contains("WoW"), "{}", err.message);
}

#[tokio::test]
async fn une_musique_absente_au_chargement_donne_un_avertissement_sans_erreur() {
    let dir = temp_dir();
    let first = env_in(dir.clone(), Opts::default());
    first.app.save_scene(music_scene("Attente", "absente.wav")).unwrap();
    let second = env_in(dir.clone(), Opts::default());
    let w = second.app.get_status().await.warning.expect("avertissement");
    assert!(w.contains("absente.wav") && w.contains("Attente"), "{w}");
    // Le fichier présent : plus d'avertissement.
    std::fs::create_dir_all(dir.join("musiques")).unwrap();
    std::fs::write(dir.join("musiques").join("absente.wav"), b"x").unwrap();
    let third = env_in(dir, Opts::default());
    assert!(third.app.get_status().await.warning.is_none());
}

/// Retouches de la Régie, diagnostic « musique sur Pause et Fin » : les six scènes livrées reçoivent une musique
/// (elle s'ajoute à leurs éléments, rien n'est perdu), la scène à l'antenne la fait entendre et mesurer, la Pause
/// qui coupe le micro ne touche pas à la musique, et l'ajout se refait après un redémarrage.
#[tokio::test]
async fn pause_et_fin_acceptent_une_musique_comme_les_autres_scenes_livrees() {
    let dir = temp_dir();
    let e = env_in(dir.clone(), Opts::default());
    e.app.set_pause_mute(true).unwrap();
    let noms: Vec<String> = e.app.list_scenes().iter().map(|s| s.name.clone()).collect();
    assert_eq!(noms, ["Démarrage", "Jeu", "Jeu + Webcam", "Webcam", "Pause", "Fin"]);
    let avant: Vec<usize> = e.app.list_scenes().iter().map(|s| s.items.len()).collect();
    for nom in &noms {
        let mut dto = e.app.list_scenes().into_iter().find(|s| &s.name == nom).unwrap();
        dto.items.push(music_scene(nom, "a.wav").items.remove(0));
        e.app.save_scene(dto).unwrap_or_else(|err| panic!("{nom} : {err:?}"));
    }
    let apres = e.app.list_scenes();
    for (i, s) in apres.iter().enumerate() {
        assert_eq!(s.items.len(), avant[i] + 1, "{} garde ses éléments et gagne la musique", s.name);
        assert_eq!(s.items.iter().filter(|it| matches!(it.kind, ItemKindDto::Music { .. })).count(), 1, "{}", s.name);
    }
    // Une seconde musique sur la même scène reste refusée.
    let mut deux = apres.iter().find(|s| s.name == "Pause").unwrap().clone();
    deux.items.push(music_scene("Pause", "b.wav").items.remove(0));
    assert!(e.app.save_scene(deux).is_err());
    // À l'antenne : chacune des six fait entendre sa musique, mesurée par le volmètre.
    for nom in &noms {
        e.app.apply_scene(nom).unwrap();
        let l = e.app.get_levels();
        assert!(l.music_available && l.music > 0.0, "{nom} : musique à l'antenne mesurée");
    }
    // La Pause coupe le micro, jamais la musique.
    e.app.apply_scene("Pause").unwrap();
    let l = e.app.get_levels();
    assert!(l.mic_muted && !l.music_muted && l.music > 0.0);
    e.app.apply_scene("Fin").unwrap();
    assert!(!e.app.get_levels().mic_muted && e.app.get_levels().music > 0.0);
    // Pendant un direct, Pause puis Fin gardent leur musique.
    e.app.start_stream().await.unwrap();
    for nom in ["Pause", "Fin", "Pause"] {
        e.app.apply_scene(nom).unwrap();
        assert!(e.app.get_levels().music_available, "{nom} en direct");
    }
    e.app.stop_stream();
    // Retirer la musique de Pause la libère seule ; Fin garde la sienne.
    let mut pause = e.app.list_scenes().into_iter().find(|s| s.name == "Pause").unwrap();
    pause.items.retain(|it| !matches!(it.kind, ItemKindDto::Music { .. }));
    e.app.save_scene(pause).unwrap();
    e.app.apply_scene("Pause").unwrap();
    assert!(!e.app.get_levels().music_available);
    e.app.apply_scene("Fin").unwrap();
    assert!(e.app.get_levels().music_available);
    // Redémarrage : les musiques de Pause (retirée) et Fin (gardée) sont relues.
    let again = env_in(dir, Opts::default());
    let relues = again.app.list_scenes();
    let musiques: Vec<&str> = relues.iter().filter(|s| s.items.iter().any(|it| matches!(it.kind, ItemKindDto::Music { .. }))).map(|s| s.name.as_str()).collect();
    assert_eq!(musiques, ["Démarrage", "Jeu", "Jeu + Webcam", "Webcam", "Fin"]);
}

#[tokio::test]
async fn la_sortie_vocal_est_validee_enregistree_retiree_et_sans_choix_aucune_source() {
    let e = env(Opts::default());
    let v = e.app.list_voice_outputs();
    assert_eq!(v.selected, None);
    assert!(v.devices.iter().any(|d| d.contains("QUANTUM600 CHAT")), "{:?}", v.devices);
    assert!(!v.devices.iter().any(|d| d.to_lowercase().contains("défaut")), "la sortie par défaut doublerait le Bureau : {:?}", v.devices);
    // Sans choix : ni tranche ni source.
    let l = e.app.get_levels();
    assert!(!l.voice_chosen && !l.voice_available && l.voice == 0.0 && !l.voice_muted);
    assert!(!e.dir.join("audio.json").exists(), "rien d'enregistré tant que rien n'a changé");
    e.app.set_voice_output(Some("  JBL QUANTUM600 CHAT ".into())).unwrap();
    assert_eq!(e.app.list_voice_outputs().selected.as_deref(), Some("JBL QUANTUM600 CHAT"));
    let l = e.app.get_levels();
    assert!(l.voice_chosen && l.voice_available && l.voice > 0.0);
    let saved = std::fs::read_to_string(e.dir.join("audio.json")).unwrap();
    assert!(saved.contains("\"voiceOutput\"") && saved.contains("QUANTUM600 CHAT"), "{saved}");
    assert!(e.app.set_voice_output(Some("a\nb".into())).is_err());
    assert!(e.app.set_voice_output(Some("x".repeat(201))).is_err());
    assert_eq!(e.app.list_voice_outputs().selected.as_deref(), Some("JBL QUANTUM600 CHAT"));
    // « Aucun » : la source disparaît et le fichier se vide.
    e.app.set_voice_output(None).unwrap();
    assert_eq!(e.app.list_voice_outputs().selected, None);
    let l = e.app.get_levels();
    assert!(!l.voice_chosen && !l.voice_available);
    assert!(!e.dir.join("audio.json").exists());
}

#[tokio::test]
async fn le_vocal_a_son_volume_sa_coupure_et_ne_touche_ni_au_micro_ni_au_jeu() {
    let e = env(Opts::default());
    e.app.set_voice_output(Some("JBL QUANTUM600 CHAT".into())).unwrap();
    assert_eq!(e.app.get_volume(ChannelDto::Voice), 1.0);
    e.app.set_volume(ChannelDto::Voice, 0.4);
    assert!((e.app.get_volume(ChannelDto::Voice) - 0.4).abs() < 1e-6);
    assert_eq!(e.app.get_volume(ChannelDto::Desktop), 1.0, "le Bureau ne change pas");
    assert_eq!(e.app.get_volume(ChannelDto::Mic), 1.0);
    e.app.set_muted(ChannelDto::Voice, true);
    let l = e.app.get_levels();
    assert!(l.voice_muted && l.voice == 0.0 && !l.mic_muted && !l.desktop_muted);
    assert!(l.desktop > 0.0, "le jeu garde son niveau");
    let json = serde_json::to_string(&l).unwrap();
    assert!(json.contains("\"voiceMuted\":true") && json.contains("\"voiceChosen\":true") && json.contains("\"voiceAvailable\":true"), "{json}");
    assert_eq!(serde_json::to_string(&ChannelDto::Voice).unwrap(), "\"Voice\"");
    e.app.set_muted(ChannelDto::Voice, false);
    assert!(!e.app.get_levels().voice_muted);
}

#[tokio::test]
async fn la_sortie_le_volume_et_la_coupure_du_vocal_sont_enregistres_et_retablis_au_demarrage() {
    let dir = temp_dir();
    // Ancien fichier : micro et musique seulement. Défauts du vocal : aucune sortie, 100 %, non coupé.
    std::fs::write(dir.join("audio.json"), r#"{"microphone":"Microphone (Realtek)","musicMuted":true}"#).unwrap();
    let e = env_in(dir.clone(), Opts::default());
    assert_eq!(e.app.list_voice_outputs().selected, None);
    assert_eq!(e.app.get_volume(ChannelDto::Voice), 1.0);
    assert!(!e.app.get_levels().voice_muted && !e.app.get_levels().voice_chosen);
    e.app.set_voice_output(Some("JBL QUANTUM600 CHAT".into())).unwrap();
    e.app.set_volume(ChannelDto::Voice, 0.3);
    e.app.set_muted(ChannelDto::Voice, true);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("audio.json")).unwrap()).unwrap();
    assert_eq!(saved["microphone"], "Microphone (Realtek)", "les autres choix sont gardés");
    assert_eq!(saved["musicMuted"], true);
    assert_eq!(saved["voiceOutput"], "JBL QUANTUM600 CHAT");
    assert!((saved["voiceVolume"].as_f64().unwrap() - 0.3).abs() < 1e-6);
    assert_eq!(saved["voiceMuted"], true);
    // Relance : sortie, volume et coupure rétablis avant tout signal.
    let again = env_in(dir.clone(), Opts::default());
    assert_eq!(again.app.list_voice_outputs().selected.as_deref(), Some("JBL QUANTUM600 CHAT"));
    assert!((again.app.get_volume(ChannelDto::Voice) - 0.3).abs() < 1e-6);
    let l = again.app.get_levels();
    assert!(l.voice_chosen && l.voice_muted);
    // Retirer la sortie garde le reste.
    again.app.set_voice_output(None).unwrap();
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("audio.json")).unwrap()).unwrap();
    assert!(saved.get("voiceOutput").is_none());
    assert_eq!(saved["microphone"], "Microphone (Realtek)");
}

#[tokio::test]
async fn un_audio_json_vocal_hors_bornes_ou_mal_type_donne_les_valeurs_par_defaut() {
    let dir = temp_dir();
    std::fs::write(dir.join("audio.json"), r#"{"voiceVolume": 7, "voiceMuted": "oui", "voiceOutput": 12}"#).unwrap();
    let e = env_in(dir, Opts::default());
    assert_eq!(e.app.get_volume(ChannelDto::Voice), 1.0);
    let l = e.app.get_levels();
    assert!(!l.voice_muted && !l.voice_chosen);
    assert_eq!(e.app.list_voice_outputs().selected, None);
}

#[tokio::test]
async fn le_canal_musique_a_son_volume_sa_coupure_et_ses_niveaux() {
    let e = env(Opts::default());
    assert_eq!(e.app.get_volume(ChannelDto::Music), 1.0);
    let l = e.app.get_levels();
    assert!(!l.music_available && l.music == 0.0 && !l.music_muted);
    // Sans musique à l'antenne : « pas de signal ».
    e.app.save_scene(music_scene("Attente", "a.wav")).unwrap();
    e.app.apply_scene("Jeu").unwrap();
    assert!(!e.app.get_levels().music_available);
    e.app.apply_scene("Attente").unwrap();
    let l = e.app.get_levels();
    assert!(l.music_available && l.music > 0.0);
    e.app.set_muted(ChannelDto::Music, true);
    let l = e.app.get_levels();
    assert!(l.music_muted && l.music == 0.0 && !l.mic_muted);
    let json = serde_json::to_string(&l).unwrap();
    assert!(json.contains("\"musicMuted\":true") && json.contains("\"musicAvailable\":true"), "{json}");
    e.app.set_volume(ChannelDto::Music, 0.4);
    assert!((e.app.get_volume(ChannelDto::Music) - 0.4).abs() < 1e-6);
    assert_eq!(serde_json::to_string(&ChannelDto::Music).unwrap(), "\"Music\"");
}

#[tokio::test]
async fn le_volume_et_la_coupure_de_la_musique_sont_enregistres_dans_audio_json() {
    let dir = temp_dir();
    // Ancien fichier : seulement le micro choisi. Défaut de la musique : 100, non coupée.
    std::fs::write(dir.join("audio.json"), r#"{"microphone":"Microphone (Realtek)"}"#).unwrap();
    let e = env_in(dir.clone(), Opts::default());
    assert_eq!(e.app.get_volume(ChannelDto::Music), 1.0);
    assert!(!e.app.get_levels().music_muted);
    e.app.set_volume(ChannelDto::Music, 0.3);
    e.app.set_muted(ChannelDto::Music, true);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("audio.json")).unwrap()).unwrap();
    assert_eq!(saved["microphone"], "Microphone (Realtek)", "le micro choisi est gardé");
    assert!((saved["musicVolume"].as_f64().unwrap() - 0.3).abs() < 1e-6);
    assert_eq!(saved["musicMuted"], true);
    // Revenir à « Automatique » n'efface pas la musique.
    e.app.set_microphone(None).unwrap();
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("audio.json")).unwrap()).unwrap();
    assert!(saved.get("microphone").is_none());
    assert_eq!(saved["musicMuted"], true);
    // Relance : volume et coupure rétablis.
    let again = env_in(dir, Opts::default());
    assert!((again.app.get_volume(ChannelDto::Music) - 0.3).abs() < 1e-6);
    assert!(again.app.get_levels().music_muted);
}

#[tokio::test]
async fn un_audio_json_illisible_ou_hors_bornes_donne_les_valeurs_par_defaut() {
    let dir = temp_dir();
    std::fs::write(dir.join("audio.json"), r#"{"musicVolume": 7, "musicMuted": "oui"}"#).unwrap();
    let e = env_in(dir.clone(), Opts::default());
    assert_eq!(e.app.get_volume(ChannelDto::Music), 1.0);
    assert!(!e.app.get_levels().music_muted);
    std::fs::write(dir.join("audio.json"), "pas du json").unwrap();
    let e = env_in(dir, Opts::default());
    assert_eq!(e.app.get_volume(ChannelDto::Music), 1.0);
}

#[tokio::test]
async fn le_tchat_a_l_antenne_est_masque_par_defaut_avec_la_boite_commune() {
    let e = env(Opts::default());
    let l = e.app.get_chat_layer();
    assert!(!l.shown);
    assert_eq!((l.x, l.y, l.w, l.h), (0.02, 0.52, 0.26, 0.44));
    assert!(!e.dir.join("profils/p1/tchat.json").exists(), "rien d'enregistré tant que rien n'a changé");
    let rec = e.chat.lock().unwrap();
    assert_eq!(rec.layer_calls.last().map(|c| c.0), Some(false), "le moteur reçoit l'état initial");
}

#[tokio::test]
async fn le_tchat_a_l_antenne_est_enregistre_borne_et_reste_apres_un_redemarrage() {
    let e = env(Opts::default());
    let want = ChatLayerDto { shown: true, x: 0.1, y: 0.2, w: 0.3, h: 0.4 };
    e.app.set_chat_layer(want).unwrap();
    assert_eq!(e.app.get_chat_layer(), want);
    {
        let rec = e.chat.lock().unwrap();
        let (shown, t) = rec.layer_calls.last().copied().unwrap();
        assert!(shown);
        assert_eq!(t, Transform { x: 0.1, y: 0.2, w: 0.3, h: 0.4 });
    }
    let v: Value = serde_json::from_str(&std::fs::read_to_string(e.dir.join("profils/p1/tchat.json")).unwrap()).unwrap();
    assert_eq!(v["shown"], json!(true));
    // Hors cadre : ramené dans l'image, taille minimale gardée.
    e.app.set_chat_layer(ChatLayerDto { shown: true, x: 0.9, y: -4.0, w: 0.5, h: 0.0 }).unwrap();
    let l = e.app.get_chat_layer();
    assert!(l.x + l.w <= 1.0 + 1e-6 && l.y >= 0.0 && l.h >= 0.05, "{l:?}");
    // Valeurs absurdes refusées sans rien changer.
    let before = e.app.get_chat_layer();
    assert!(e.app.set_chat_layer(ChatLayerDto { shown: true, x: f64::NAN, y: 0.0, w: 0.3, h: 0.3 }).is_err());
    assert_eq!(e.app.get_chat_layer(), before);
    // Redémarrage sur les mêmes fichiers.
    let again = env_in(e.dir.clone(), Opts::default());
    assert_eq!(again.app.get_chat_layer(), before);
    assert_eq!(again.chat.lock().unwrap().layer_calls.last().map(|c| c.0), Some(true));
}

#[tokio::test]
async fn un_fichier_tchat_illisible_vaut_masque_et_boite_par_defaut() {
    let dir = temp_dir();
    std::fs::write(dir.join("tchat.json"), "{pas du json").unwrap();
    let e = env_in(dir, Opts::default());
    let l = e.app.get_chat_layer();
    assert!(!l.shown);
    assert_eq!((l.x, l.w), (0.02, 0.26));
}

#[tokio::test]
async fn la_charge_du_direct_fait_passer_le_tchat_en_econome_puis_le_ramene_apres_dix_secondes() {
    use studio_app::chat_overlay::ChatMode;
    let e = env(Opts::default());
    let t0 = std::time::Instant::now();
    assert_eq!(e.app.chat_mode(), ChatMode::Animated);
    // Hors direct : rien ne change.
    e.app.poll_chat_load(t0);
    assert_eq!(e.app.chat_mode(), ChatMode::Animated);
    // Direct fluide : 120 images en 2 s.
    *e.output.lock().unwrap() = Some((1000, 0));
    e.app.poll_chat_load(t0 + Duration::from_secs(2));
    *e.output.lock().unwrap() = Some((1120, 0));
    e.app.poll_chat_load(t0 + Duration::from_secs(4));
    assert_eq!(e.app.chat_mode(), ChatMode::Animated);
    // Un jeu démarre : 80 images en 2 s, soit 40 par seconde.
    *e.output.lock().unwrap() = Some((1200, 0));
    e.app.poll_chat_load(t0 + Duration::from_secs(6));
    assert_eq!(e.app.chat_mode(), ChatMode::Economy);
    // Retour au calme : 10 s sans retard avant de revenir.
    for (i, s) in [8u64, 10, 12, 14, 16].into_iter().enumerate() {
        *e.output.lock().unwrap() = Some((1200 + 120 * (i as u64 + 1), 0));
        e.app.poll_chat_load(t0 + Duration::from_secs(s));
        assert_eq!(e.app.chat_mode(), ChatMode::Economy, "à {s} s");
    }
    *e.output.lock().unwrap() = Some((1200 + 120 * 6, 0));
    e.app.poll_chat_load(t0 + Duration::from_secs(18));
    assert_eq!(e.app.chat_mode(), ChatMode::Animated);
}

// ---------------------------------------------------------------------------------------------
// Identifiants de scènes et raccourcis du Stream Deck

fn png_header(w: u32, h: u32) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&w.to_be_bytes());
    v.extend_from_slice(&h.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    v
}

fn b64(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[tokio::test]
async fn un_fichier_de_scenes_sans_identifiants_est_complete_et_reecrit_une_fois() {
    let dir = temp_dir();
    // Fichier de version 2 écrit avant les identifiants : une scène livrée, une scène à l'utilisateur.
    let old = r#"{"version":2,"scenes":[
      {"name":"Jeu","items":[{"kind":{"type":"Screen"},"transform":{"x":0,"y":0,"w":1,"h":1}}]},
      {"name":"Ma scène","items":[]}]}"#;
    std::fs::write(dir.join("scenes.json"), old).unwrap();
    let e = env_in(dir.clone(), Opts::default());
    let first: Vec<(String, String)> = e.app.list_scenes().into_iter().map(|s| (s.id, s.name)).collect();
    assert_eq!(first[0], ("jeu".to_string(), "Jeu".to_string()), "la scène livrée garde son identifiant fixe");
    assert_eq!(first[1].1, "Ma scène");
    assert!(studio_core::scene::is_valid_scene_id(&first[1].0), "{}", first[1].0);
    // Le fichier est réécrit avec les identifiants : un nouveau démarrage les retrouve tels quels.
    let on_disk = std::fs::read_to_string(dir.join("profils/p1/scenes.json")).unwrap();
    assert!(on_disk.contains(&format!("\"id\": \"{}\"", first[1].0)), "{on_disk}");
    drop(e);
    let again = env_in(dir, Opts::default());
    let second: Vec<(String, String)> = again.app.list_scenes().into_iter().map(|s| (s.id, s.name)).collect();
    assert_eq!(first, second, "les identifiants ne changent plus");
}

#[tokio::test]
async fn les_raccourcis_suivent_les_scenes_enregistrees() {
    let e = env(Opts::default());
    let folder = e.app.shortcuts_folder().unwrap();
    assert_eq!(folder, e.dir.join("raccourcis"));
    let urls = |dir: &std::path::Path| {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|x| x.ok())
            .map(|x| x.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".url"))
            .collect();
        v.sort();
        v
    };
    assert_eq!(urls(&folder), ["Démarrage.url", "Fin.url", "Jeu + Webcam.url", "Jeu.url", "Pause.url", "Webcam.url"]);
    // Nouvelle scène : un identifiant et un raccourci.
    e.app.save_scene(scene_dto("Course")).unwrap();
    let id = e.app.list_scenes().into_iter().find(|s| s.name == "Course").unwrap().id;
    assert!(studio_core::scene::is_valid_scene_id(&id));
    assert!(urls(&folder).contains(&"Course.url".to_string()));
    let path = e.app.scene_shortcut(&id).unwrap();
    assert_eq!(path, folder.join("Course.url"));
    assert!(std::fs::read_to_string(&path).unwrap().contains(&format!("URL=streamlight://scene/{id}")));
    // Enregistrer de nouveau la scène par son nom garde son identifiant.
    e.app.save_scene(scene_dto("Course")).unwrap();
    assert_eq!(e.app.list_scenes().into_iter().find(|s| s.name == "Course").unwrap().id, id);
    // Renommer par l'identifiant : même scène, nouveau raccourci, l'ancien reste.
    let mut renamed = scene_dto("Course finale");
    renamed.id = id.clone();
    e.app.save_scene(renamed).unwrap();
    let scenes = e.app.list_scenes();
    assert_eq!(scenes.iter().filter(|s| s.id == id).count(), 1, "pas de doublon");
    assert_eq!(scenes.len(), 7);
    assert!(urls(&folder).contains(&"Course finale.url".to_string()));
    assert!(urls(&folder).contains(&"Course.url".to_string()), "l'ancien raccourci est gardé");
    assert_eq!(e.app.scene_name_for_id(&id).as_deref(), Some("Course finale"));
    assert_eq!(e.app.scene_name_for_id("inconnu"), None);
}

#[tokio::test]
async fn un_renommage_garde_la_scene_a_l_antenne() {
    let e = env(Opts::default());
    e.app.apply_scene("Jeu").unwrap();
    let mut renamed = scene_dto("Jeu principal");
    renamed.id = "jeu".into();
    e.app.save_scene(renamed).unwrap();
    assert_eq!(e.app.scene_name_for_id("jeu").as_deref(), Some("Jeu principal"));
    // La scène à l'antenne est toujours la même : la réappliquer par son nouveau nom marche.
    e.app.apply_scene("Jeu principal").unwrap();
}

#[tokio::test]
async fn l_icone_d_un_raccourci_vient_de_la_vignette() {
    let e = env(Opts::default());
    let png = png_header(256, 256);
    e.app.set_scene_icon("jeu", &b64(&png)).unwrap();
    let ico = std::fs::read(e.dir.join("raccourcis/.icones/jeu.ico")).unwrap();
    assert_eq!(&ico[22..], &png[..]);
    assert_eq!(e.app.set_scene_icon("inconnu", &b64(&png)).unwrap_err().code, "scene_inconnue");
    assert_eq!(e.app.set_scene_icon("jeu", "pas du base64 !").unwrap_err().code, "icone");
    assert_eq!(e.app.set_scene_icon("jeu", &b64(b"pas un png")).unwrap_err().code, "icone");
    assert_eq!(e.app.scene_shortcut("inconnu").unwrap_err().code, "scene_inconnue");
}


// ---------------------------------------------------------------------------------------------
// Transitions entre scènes (une par scène, jouée à l'arrivée)

fn with_transition(e: &Env, name: &str, transition: Option<&str>) {
    let mut dto = e.app.list_scenes().into_iter().find(|s| s.name == name).unwrap();
    dto.transition = transition.map(str::to_string);
    e.app.save_scene(dto).unwrap();
}

async fn on_air(e: &Env) -> Option<String> {
    e.app.get_status().await.current_scene
}

#[tokio::test]
async fn la_transition_de_la_scene_d_arrivee_est_jouee_et_la_scene_change_a_la_coupe() {
    let e = env(Opts::default());
    with_transition(&e, "Jeu", Some("tuiles"));
    with_transition(&e, "Pause", Some("briques"));
    // Première scène : rien à recouvrir, coupe immédiate.
    e.app.apply_scene("Démarrage").unwrap();
    assert_eq!(on_air(&e).await.as_deref(), Some("Démarrage"));
    assert!(e.plays.lock().unwrap().is_empty());
    // Arrivée sur Jeu : le volet des Tuiles démarre, la scène n'a pas encore changé.
    e.app.apply_scene("Jeu").unwrap();
    assert!(e.plays.lock().unwrap()[0].ends_with("tuiles/transition.webm"));
    assert_eq!(on_air(&e).await.as_deref(), Some("Démarrage"));
    e.clock.advance(Duration::from_millis(569));
    e.app.tick_transitions();
    assert_eq!(on_air(&e).await.as_deref(), Some("Démarrage"));
    e.clock.advance(Duration::from_millis(1));
    e.app.tick_transitions();
    assert_eq!(on_air(&e).await.as_deref(), Some("Jeu"));
    // Fin du volet, puis une scène sans transition change aussitôt, et celle de Pause est la sienne.
    e.clock.advance(Duration::from_millis(700));
    e.app.tick_transitions();
    e.app.apply_scene("Webcam").unwrap();
    assert_eq!(on_air(&e).await.as_deref(), Some("Webcam"));
    assert_eq!(e.plays.lock().unwrap().len(), 1);
    e.app.apply_scene("Pause").unwrap();
    assert!(e.plays.lock().unwrap()[1].ends_with("briques/transition.webm"));
}

#[tokio::test]
async fn sans_transition_connue_ou_pour_la_scene_deja_a_l_antenne_la_coupe_est_franche() {
    let e = env(Opts::default());
    with_transition(&e, "Jeu", Some("inconnue"));
    with_transition(&e, "Pause", Some("tuiles"));
    e.app.apply_scene("Démarrage").unwrap();
    e.app.apply_scene("Jeu").unwrap();
    assert_eq!(on_air(&e).await.as_deref(), Some("Jeu"), "identifiant inconnu : Aucune");
    e.app.apply_scene("Pause").unwrap();
    e.clock.advance(Duration::from_millis(1300));
    e.app.tick_transitions();
    let plays = e.plays.lock().unwrap().len();
    assert_eq!(plays, 1);
    // Scène déjà à l'antenne : aucun nouveau volet.
    e.app.apply_scene("Pause").unwrap();
    assert_eq!(e.plays.lock().unwrap().len(), plays);
}

#[tokio::test]
async fn des_demandes_rapprochees_gardent_la_derniere_scene_avec_un_seul_volet() {
    let e = env(Opts::default());
    with_transition(&e, "Jeu", Some("tuiles"));
    with_transition(&e, "Pause", Some("briques"));
    e.app.apply_scene("Démarrage").unwrap();
    e.app.apply_scene("Jeu").unwrap();
    e.clock.advance(Duration::from_millis(200));
    e.app.apply_scene("Pause").unwrap();
    assert_eq!(e.plays.lock().unwrap().len(), 1, "un seul volet à la fois");
    e.clock.advance(Duration::from_millis(400));
    e.app.tick_transitions();
    assert_eq!(on_air(&e).await.as_deref(), Some("Pause"));
}

#[tokio::test]
async fn la_musique_part_a_la_coupe_et_non_a_la_demande() {
    let e = env(Opts::default());
    let mut dto = music_scene("Attente", "a.wav");
    dto.transition = Some("tuiles".into());
    e.app.save_scene(dto).unwrap();
    e.app.apply_scene("Jeu").unwrap();
    e.app.apply_scene("Attente").unwrap();
    assert!(!e.app.get_levels().music_available, "demande : la musique n'est pas encore à l'antenne");
    e.clock.advance(Duration::from_millis(570));
    e.app.tick_transitions();
    assert!(e.app.get_levels().music_available, "coupe : la musique est à l'antenne");
}

#[tokio::test]
async fn la_transition_est_enregistree_relue_et_un_ancien_fichier_se_lit_sans_champ() {
    let dir = temp_dir();
    let e = env_in(dir.clone(), Opts::default());
    with_transition(&e, "Jeu", Some("briques"));
    let again = env_in(dir.clone(), Opts::default());
    let scenes = again.app.list_scenes();
    assert_eq!(scenes.iter().find(|s| s.name == "Jeu").unwrap().transition.as_deref(), Some("briques"));
    assert_eq!(scenes.iter().find(|s| s.name == "Pause").unwrap().transition, None);
    let json = std::fs::read_to_string(dir.join("profils/p1/scenes.json")).unwrap();
    assert_eq!(json.matches("\"transition\"").count(), 1, "seule la scène réglée porte le champ");
    // Un fichier sans le champ se lit sans migration ni erreur.
    let text = r#"[{"id":"jeu","name":"Jeu","items":[]}]"#;
    let dtos: Vec<SceneDto> = serde_json::from_str(text).unwrap();
    assert_eq!(dtos[0].transition, None);
    assert_eq!(dtos[0].clone().into_scene().unwrap().transition, None);
}

// Format de la sortie vidéo : 4/3, 16/9 (défaut), 21/9

#[tokio::test]
async fn le_format_de_sortie_vaut_16_9_sans_reglage_ni_fichier() {
    let e = env(Opts::default());
    assert_eq!(e.app.get_status().await.output_format, "16:9");
    assert_eq!(*e.format.lock().unwrap(), studio_core::format::OutputFormat::R16x9);
    assert!(!e.dir.join("sortie.json").exists());
}

#[tokio::test]
async fn le_format_de_sortie_est_applique_au_moteur_enregistre_puis_relu_au_lancement() {
    use studio_core::format::OutputFormat;
    let dir = temp_dir();
    let e = env_in(dir.clone(), Opts::default());
    e.app.set_output_format("21:9").unwrap();
    assert_eq!(*e.format.lock().unwrap(), OutputFormat::R21x9);
    assert_eq!(e.app.get_status().await.output_format, "21:9");
    e.app.set_output_format("4:3").unwrap();
    assert_eq!(e.app.get_status().await.output_format, "4:3");
    // Un nouveau lancement retrouve le choix et le donne au moteur avant la première scène.
    let again = env_in(dir.clone(), Opts::default());
    assert_eq!(again.app.get_status().await.output_format, "4:3");
    assert_eq!(*again.format.lock().unwrap(), OutputFormat::R4x3);
    // Revenir à 16/9 efface le fichier : l'état est celui d'origine.
    again.app.set_output_format("16:9").unwrap();
    assert!(!dir.join("sortie.json").exists());
}

#[tokio::test]
async fn un_fichier_de_format_illisible_vaut_16_9_sans_erreur() {
    for contenu in ["pas du json", r#"{"format":"5:4"}"#, r#"{"format":16}"#, "[]"] {
        let dir = temp_dir();
        std::fs::write(dir.join("sortie.json"), contenu).unwrap();
        let e = env_in(dir, Opts::default());
        assert_eq!(e.app.get_status().await.output_format, "16:9", "{contenu}");
    }
}

#[tokio::test]
async fn le_format_de_sortie_est_refuse_en_direct_et_pour_un_identifiant_inconnu() {
    let e = env(Opts::default());
    for mauvais in ["", "16/9", "5:4", "21:9 "] {
        assert!(e.app.set_output_format(mauvais).is_err(), "{mauvais:?}");
    }
    e.app.apply_initial_scene();
    e.app.start_stream().await.unwrap();
    let err = e.app.set_output_format("21:9").unwrap_err();
    assert_eq!(err.code, "en_direct");
    assert_eq!(e.app.get_status().await.output_format, "16:9");
    assert_eq!(*e.format.lock().unwrap(), studio_core::format::OutputFormat::R16x9);
    e.app.stop_stream();
    e.app.set_output_format("21:9").unwrap();
}

// Image de la webcam : luminosité, contraste, balance des blancs, par caméra

fn image(b: i32, c: i32, w: i32) -> studio_core::webcam_image::WebcamImage {
    studio_core::webcam_image::WebcamImage { brightness: b, contrast: c, warmth: w, tint: 0 }
}

fn dto(b: i32, c: i32, w: i32) -> WebcamImageDto {
    WebcamImageDto { brightness: b, contrast: c, warmth: w, tint: 0 }
}

#[tokio::test]
async fn l_image_de_la_webcam_est_neutre_au_depart_et_sans_fichier() {
    let e = env(Opts::default());
    assert_eq!(e.app.list_webcams().image, dto(0, 0, 0));
    assert!(!e.dir.join("profils/p1/image-webcam.json").exists());
}

#[tokio::test]
async fn l_image_de_la_webcam_est_bornee_appliquee_au_moteur_et_enregistree_par_camera() {
    let dir = temp_dir();
    let e = env_in(dir.clone(), Opts::default());
    e.app.set_webcam_image(500, -500, 20, 0).unwrap();
    assert_eq!(e.app.list_webcams().image, dto(100, -100, 20), "bornes");
    assert_eq!(*e.images.lock().unwrap().last().unwrap(), image(100, -100, 20));
    e.app.set_webcam_image(10, 20, 30, 0).unwrap();
    // Une autre caméra a ses propres réglages (neutres au départ), rechargés à chaque changement.
    e.app.set_webcam(Some("Cam B".into())).unwrap();
    assert_eq!(e.app.list_webcams().image, dto(0, 0, 0));
    assert_eq!(*e.images.lock().unwrap().last().unwrap(), image(0, 0, 0));
    e.app.set_webcam_image(-5, 0, 0, 0).unwrap();
    e.app.set_webcam(None).unwrap();
    assert_eq!(e.app.list_webcams().image, dto(10, 20, 30));
    assert_eq!(*e.images.lock().unwrap().last().unwrap(), image(10, 20, 30));
    // Relancé : les réglages de la caméra choisie sont donnés au moteur avant la première scène.
    let again = env_in(dir.clone(), Opts::default());
    again.app.apply_initial_scene();
    assert_eq!(again.app.list_webcams().image, dto(10, 20, 30));
    assert_eq!(*again.images.lock().unwrap().last().unwrap(), image(10, 20, 30));
    again.app.set_webcam(Some("Cam B".into())).unwrap();
    assert_eq!(again.app.list_webcams().image, dto(-5, 0, 0));
    // Le retour au neutre n'écrit plus rien pour cette caméra.
    again.app.set_webcam_image(0, 0, 0, 0).unwrap();
    again.app.set_webcam(None).unwrap();
    again.app.set_webcam_image(0, 0, 0, 0).unwrap();
    assert!(!dir.join("profils/p1/image-webcam.json").exists());
}

#[tokio::test]
async fn un_fichier_d_image_illisible_ou_ancien_vaut_neutre_sans_erreur() {
    for contenu in ["pas du json", "[]", r#"{"cameras":{"": {"brightness":"x"}}}"#, r#"{}"#] {
        let dir = temp_dir();
        std::fs::write(dir.join("image-webcam.json"), contenu).unwrap();
        let e = env_in(dir, Opts::default());
        assert_eq!(e.app.list_webcams().image, dto(0, 0, 0), "{contenu}");
    }
    // Valeurs hors bornes sur disque : ramenées dans les bornes.
    let dir = temp_dir();
    std::fs::write(dir.join("image-webcam.json"), r#"{"cameras":{"":{"brightness":900,"contrast":-900,"warmth":7}}}"#).unwrap();
    let e = env_in(dir, Opts::default());
    assert_eq!(e.app.list_webcams().image, dto(100, -100, 7));
}

#[tokio::test]
async fn la_teinte_est_bornee_appliquee_au_moteur_enregistree_et_relue() {
    let dir = temp_dir();
    let e = env_in(dir.clone(), Opts::default());
    e.app.set_webcam_image(0, 0, 10, 900).unwrap();
    let voulu = studio_core::webcam_image::WebcamImage { brightness: 0, contrast: 0, warmth: 10, tint: 100 };
    assert_eq!(*e.images.lock().unwrap().last().unwrap(), voulu, "bornes");
    assert_eq!(e.app.list_webcams().image, WebcamImageDto { brightness: 0, contrast: 0, warmth: 10, tint: 100 });
    let again = env_in(dir.clone(), Opts::default());
    again.app.apply_initial_scene();
    assert_eq!(again.app.list_webcams().image.tint, 100, "relue au lancement");
    // La teinte seule suffit à ne pas être neutre : le fichier existe, puis disparaît au retour à zéro.
    again.app.set_webcam_image(0, 0, 0, -30).unwrap();
    assert!(dir.join("profils/p1/image-webcam.json").exists());
    again.app.set_webcam_image(0, 0, 0, 0).unwrap();
    assert!(!dir.join("profils/p1/image-webcam.json").exists());
}

#[tokio::test]
async fn un_ancien_fichier_d_image_sans_teinte_reste_lisible() {
    let dir = temp_dir();
    std::fs::write(dir.join("image-webcam.json"), r#"{"cameras":{"":{"brightness":5,"contrast":-6,"warmth":7}}}"#).unwrap();
    let e = env_in(dir, Opts::default());
    assert_eq!(e.app.list_webcams().image, dto(5, -6, 7));
}

#[tokio::test]
async fn l_image_de_la_webcam_se_regle_aussi_pendant_un_direct() {
    let e = env(Opts::default());
    e.app.apply_initial_scene();
    e.app.start_stream().await.unwrap();
    e.app.set_webcam_image(0, 0, 40, 0).unwrap();
    assert_eq!(*e.images.lock().unwrap().last().unwrap(), image(0, 0, 40));
    assert_eq!(e.starts.load(std::sync::atomic::Ordering::SeqCst), 1, "le direct n'est pas touché");
}

// ---------------------------------------------------------------------------------------------
// Fiche de scène : visibilité des calques, renommer, dupliquer, supprimer, ordre, ajouts

fn texte(t: &str, visible: bool) -> SceneItemDto {
    SceneItemDto { kind: ItemKindDto::Text { text: t.into() }, transform: TransformDto { x: 0.1, y: 0.1, w: 0.5, h: 0.2 }, mirror: false, visible }
}

fn urls_de(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir.join("raccourcis")).unwrap().filter_map(|x| x.ok()).map(|x| x.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".url")).collect();
    v.sort();
    v
}

#[tokio::test]
async fn un_calque_masque_reste_dans_la_scene_mais_n_est_pas_mis_a_l_antenne() {
    let dir = temp_dir();
    let e = env_in(dir.clone(), Opts::default());
    let mut s = scene_dto("Annonce");
    s.items = vec![texte("Visible", true), texte("Caché", false)];
    e.app.save_scene(s).unwrap();
    e.app.apply_scene("Annonce").unwrap();
    let on_air: Vec<String> = e.fonts.lock().unwrap().iter().map(|f| f.text.clone()).collect();
    assert_eq!(on_air, ["Visible"], "le calque masqué n'est pas mis à l'antenne");
    // Enregistré : relu avec son état, et seul le masqué porte le champ.
    let saved = e.app.list_scenes().into_iter().find(|s| s.name == "Annonce").unwrap();
    assert_eq!(saved.items.iter().map(|i| i.visible).collect::<Vec<_>>(), [true, false]);
    let json = std::fs::read_to_string(dir.join("profils/p1/scenes.json")).unwrap();
    assert_eq!(json.matches("\"visible\"").count(), 1, "{json}");
    drop(e);
    let again = env_in(dir.clone(), Opts::default());
    let relu = again.app.list_scenes().into_iter().find(|s| s.name == "Annonce").unwrap();
    assert_eq!(relu.items.iter().map(|i| i.visible).collect::<Vec<_>>(), [true, false]);
    // Réafficher en direct : la scène à l'antenne est remise à jour avec le calque.
    again.app.apply_scene("Annonce").unwrap();
    let mut s = relu;
    s.items[1].visible = true;
    again.app.save_scene(s).unwrap();
    let on_air: Vec<String> = again.fonts.lock().unwrap().iter().map(|f| f.text.clone()).collect();
    assert_eq!(on_air, ["Visible", "Caché"]);
}

#[tokio::test]
async fn changer_l_ordre_des_calques_a_l_antenne_change_l_empilement_du_moteur() {
    let e = env(Opts::default());
    let mut s = scene_dto("Annonce");
    s.items = vec![texte("Dessous", true), texte("Dessus", true)];
    e.app.save_scene(s).unwrap();
    e.app.apply_scene("Annonce").unwrap();
    let ordre = |e: &Env| -> Vec<String> { e.fonts.lock().unwrap().iter().map(|f| f.text.clone()).collect() };
    assert_eq!(ordre(&e), ["Dessous", "Dessus"]);
    // Les deux lignes échangent leur place pendant que la scène est à l'antenne : le moteur la reçoit dans le nouvel ordre.
    let mut s = e.app.list_scenes().into_iter().find(|s| s.name == "Annonce").unwrap();
    s.items.reverse();
    e.app.save_scene(s).unwrap();
    assert_eq!(ordre(&e), ["Dessus", "Dessous"]);
    // Et c'est l'ordre enregistré, relu tel quel.
    let relu = e.app.list_scenes().into_iter().find(|s| s.name == "Annonce").unwrap();
    assert_eq!(relu.items.len(), 2);
}

#[tokio::test]
async fn un_ancien_fichier_sans_champ_visible_affiche_tous_ses_calques() {
    let dir = temp_dir();
    let old = r#"{"version":2,"scenes":[{"id":"jeu","name":"Jeu","items":[{"kind":{"type":"Screen"},"transform":{"x":0,"y":0,"w":1,"h":1}}]}]}"#;
    std::fs::write(dir.join("scenes.json"), old).unwrap();
    let e = env_in(dir, Opts::default());
    assert!(e.app.list_scenes()[0].items.iter().all(|i| i.visible));
}

#[tokio::test]
async fn l_ordre_des_calques_et_l_ajout_d_ecran_et_de_webcam_sont_enregistres() {
    let e = env(Opts::default());
    let mut s = e.app.list_scenes().into_iter().find(|s| s.name == "Pause").unwrap();
    let avant: Vec<ItemKindDto> = s.items.iter().map(|i| i.kind.clone()).collect();
    s.items.reverse();
    // Écran et Webcam s'ajoutent dans une scène qui n'en a pas.
    s.items.push(SceneItemDto { kind: ItemKindDto::Screen, transform: TransformDto { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, mirror: false, visible: true });
    s.items.push(SceneItemDto { kind: ItemKindDto::Webcam, transform: TransformDto { x: 0.7, y: 0.7, w: 0.2, h: 0.2 }, mirror: false, visible: true });
    e.app.save_scene(s).unwrap();
    let relu = e.app.list_scenes().into_iter().find(|s| s.name == "Pause").unwrap();
    let kinds: Vec<ItemKindDto> = relu.items.iter().map(|i| i.kind.clone()).collect();
    let mut attendu: Vec<ItemKindDto> = avant.into_iter().rev().collect();
    attendu.push(ItemKindDto::Screen);
    attendu.push(ItemKindDto::Webcam);
    assert_eq!(kinds, attendu);
}

#[tokio::test]
async fn dupliquer_une_scene_cree_un_nouvel_identifiant_et_un_raccourci_au_meme_contenu() {
    let e = env(Opts::default());
    let mut copie = e.app.list_scenes().into_iter().find(|s| s.name == "Pause").unwrap();
    let ancien = copie.id.clone();
    copie.id = String::new();
    copie.name = "Pause (copie)".into();
    e.app.save_scene(copie).unwrap();
    let scenes = e.app.list_scenes();
    let pause = scenes.iter().find(|s| s.name == "Pause").unwrap();
    let nouvelle = scenes.iter().find(|s| s.name == "Pause (copie)").unwrap();
    assert_ne!(nouvelle.id, ancien);
    assert!(studio_core::scene::is_valid_scene_id(&nouvelle.id));
    assert_eq!(nouvelle.items, pause.items);
    assert_eq!(nouvelle.transition, pause.transition);
    assert_eq!(scenes.len(), 7);
    assert_eq!(pause.id, "pause", "l'original garde son identifiant");
    assert!(urls_de(&e.dir).contains(&"Pause (copie).url".to_string()));
}

#[tokio::test]
async fn supprimer_une_scene_retire_son_raccourci_et_refuse_la_derniere_et_les_inconnues() {
    let e = env(Opts::default());
    e.app.shortcuts_folder().unwrap();
    assert!(urls_de(&e.dir).contains(&"Fin.url".to_string()));
    e.app.delete_scene("Fin").unwrap();
    let names: Vec<String> = e.app.list_scenes().into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["Démarrage", "Jeu", "Jeu + Webcam", "Webcam", "Pause"]);
    assert!(!urls_de(&e.dir).contains(&"Fin.url".to_string()), "le raccourci de la scène supprimée est retiré");
    assert_eq!(e.app.delete_scene("Inconnue").unwrap_err().code, "scene_inconnue");
    // Relu après redémarrage.
    let dir = e.dir.clone();
    drop(e);
    let again = env_in(dir, Opts::default());
    assert_eq!(again.app.list_scenes().len(), 5);
    // La dernière scène ne se supprime pas.
    for n in ["Démarrage", "Jeu", "Jeu + Webcam", "Webcam"] {
        again.app.delete_scene(n).unwrap();
    }
    assert_eq!(again.app.delete_scene("Pause").unwrap_err().code, "derniere_scene");
    assert_eq!(again.app.list_scenes().len(), 1);
}

#[tokio::test]
async fn supprimer_la_scene_a_l_antenne_affiche_d_abord_sa_voisine() {
    let e = env(Opts::default());
    e.app.apply_scene("Jeu").unwrap();
    e.app.delete_scene("Jeu").unwrap();
    assert!(e.app.list_scenes().iter().all(|s| s.name != "Jeu"));
    let now = e.app.get_status().await.current_scene.unwrap();
    assert_eq!(now, "Jeu + Webcam", "la suivante prend sa place à l'antenne");
    // Dernière de la liste : la précédente.
    e.app.apply_scene("Fin").unwrap();
    e.app.delete_scene("Fin").unwrap();
    assert_eq!(e.app.get_status().await.current_scene.as_deref(), Some("Pause"));
}

// ---------------------------------------------------------------------------------------------
// Profils de stream Twitch

fn cat(id: &str, name: &str) -> CategoryDto {
    CategoryDto { id: id.into(), name: name.into(), box_art_url: format!("https://static-cdn.jtvnw.net/ttv-boxart/{id}-52x72.jpg") }
}

fn active_of(p: &ProfilesDto) -> &ProfileDto {
    let id = p.active.as_ref().expect("un profil actif");
    p.profiles.iter().find(|x| &x.id == id).unwrap()
}

#[tokio::test]
async fn profil_creer_nomme_nouveau_profil_devient_actif_sans_envoi_et_dit_titre_requis() {
    let e = env(Opts::default());
    let none = e.app.list_profiles();
    assert_eq!(none.profiles.len(), 1);
    assert_eq!(active_of(&none).name, "Mon profil");
    assert_eq!(none.status.state, "idle");
    let p = e.app.create_profile().await.unwrap();
    assert_eq!(p.profiles.len(), 2);
    assert_eq!(active_of(&p).name, "Nouveau profil");
    assert_eq!(active_of(&p).title, "");
    assert_eq!(p.status.state, "failed");
    assert_eq!(p.status.kind.as_deref(), Some("title"));
    assert_eq!(p.status.message.as_deref(), Some("Titre requis"));
    assert!(e.twitch.updates.lock().unwrap().is_empty(), "rien n'est envoyé tant que le titre est vide");
    let p2 = e.app.create_profile().await.unwrap();
    assert_eq!(active_of(&p2).name, "Nouveau profil 2");
    assert_eq!(p2.profiles.len(), 3);
}

#[tokio::test]
async fn profil_modifier_le_titre_l_enregistre_puis_l_envoie_a_twitch_et_dit_quand() {
    let e = env(Opts::default());
    e.app.create_profile().await.unwrap();
    let p = e.app.set_profile_title("ARC Raiders : raids du soir").await.unwrap();
    assert_eq!(active_of(&p).title, "ARC Raiders : raids du soir");
    assert_eq!(p.status.state, "sent");
    assert!(p.status.at.unwrap() > 0);
    assert_eq!(*e.twitch.updates.lock().unwrap(), vec![("ARC Raiders : raids du soir".to_string(), String::new(), vec![])]);
    // Le titre de 141 caractères est refusé et rien ne change.
    let err = e.app.set_profile_title(&"x".repeat(141)).await.unwrap_err();
    assert_eq!(err.code, "titre_invalide");
    assert_eq!(active_of(&e.app.list_profiles()).title, "ARC Raiders : raids du soir");
    // Vider le titre : enregistré, plus rien d'envoyé, « Titre requis ».
    let p = e.app.set_profile_title("   ").await.unwrap();
    assert_eq!(active_of(&p).title, "");
    assert_eq!(p.status.message.as_deref(), Some("Titre requis"));
    assert_eq!(e.twitch.updates.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn profil_categorie_et_tags_sont_enregistres_et_envoyes_avec_le_titre() {
    let e = env(Opts::default());
    e.app.create_profile().await.unwrap();
    e.app.set_profile_title("Titre").await.unwrap();
    let p = e.app.set_profile_category(Some(cat("1234", "ARC Raiders"))).await.unwrap();
    assert_eq!(active_of(&p).category.as_ref().unwrap().name, "ARC Raiders");
    let p = e.app.set_profile_tags(vec!["FPS".into(), "fps".into(), " Français ".into(), "Coop".into()]).await.unwrap();
    assert_eq!(active_of(&p).tags, ["FPS", "Français", "Coop"]);
    let last = e.twitch.updates.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last, ("Titre".to_string(), "1234".to_string(), vec!["FPS".to_string(), "Français".to_string(), "Coop".to_string()]));
    // Un tag invalide ou un onzième tag est refusé, le profil ne change pas.
    assert_eq!(e.app.set_profile_tags(vec!["deux mots".into()]).await.unwrap_err().code, "tags_invalides");
    let onze: Vec<String> = (0..11).map(|i| format!("t{i}")).collect();
    assert_eq!(e.app.set_profile_tags(onze).await.unwrap_err().code, "tags_invalides");
    assert_eq!(active_of(&e.app.list_profiles()).tags.len(), 3);
    // Effacer la catégorie : game_id vide.
    e.app.set_profile_category(None).await.unwrap();
    assert_eq!(e.twitch.updates.lock().unwrap().last().unwrap().1, "");
    // Une catégorie sans identifiant ou sans nom est refusée.
    assert_eq!(e.app.set_profile_category(Some(cat("", "X"))).await.unwrap_err().code, "categorie_invalide");
}

#[tokio::test]
async fn profil_appeler_un_profil_regle_la_chaine_tout_de_suite() {
    let e = env(Opts::default());
    let a = e.app.create_profile().await.unwrap().active.unwrap();
    e.app.set_profile_title("Titre A").await.unwrap();
    e.app.set_profile_category(Some(cat("1", "Jeu A"))).await.unwrap();
    e.app.set_profile_tags(vec!["A1".into()]).await.unwrap();
    let b = e.app.create_profile().await.unwrap().active.unwrap();
    e.app.set_profile_title("Titre B").await.unwrap();
    let before = e.twitch.updates.lock().unwrap().len();
    let p = e.app.select_profile(&a).await.unwrap();
    assert_eq!(p.active.as_deref(), Some(a.as_str()));
    assert_eq!(p.status.state, "sent");
    assert_eq!(e.twitch.updates.lock().unwrap().len(), before + 1);
    assert_eq!(e.twitch.updates.lock().unwrap().last().cloned().unwrap(), ("Titre A".to_string(), "1".to_string(), vec!["A1".to_string()]));
    assert_ne!(a, b);
    assert_eq!(e.app.select_profile("zzz").await.unwrap_err().code, "profil_inconnu");
}

#[tokio::test]
async fn profil_renommer_dupliquer_supprimer() {
    let e = env(Opts::default());
    let a = e.app.create_profile().await.unwrap().active.unwrap();
    e.app.set_profile_title("Titre A").await.unwrap();
    e.app.set_profile_tags(vec!["FPS".into()]).await.unwrap();
    let b = e.app.create_profile().await.unwrap().active.unwrap();
    let p = e.app.rename_profile(&a, "ARC Raiders").await.unwrap();
    assert_eq!(p.profiles.iter().find(|x| x.id == a).unwrap().name, "ARC Raiders");
    // Nom pris (casse ignorée), vide ou trop long : refusés.
    assert_eq!(e.app.rename_profile(&b, "arc raiders").await.unwrap_err().code, "nom_pris");
    assert_eq!(e.app.rename_profile(&b, "  ").await.unwrap_err().code, "nom_invalide");
    assert_eq!(e.app.rename_profile(&b, &"x".repeat(61)).await.unwrap_err().code, "nom_invalide");
    // Garder son propre nom est permis.
    e.app.rename_profile(&a, "ARC Raiders").await.unwrap();
    // Dupliquer : copie nommée « <nom> copie », qui ne devient pas active et ne touche pas Twitch.
    let sent = e.twitch.updates.lock().unwrap().len();
    let p = e.app.duplicate_profile(&a).await.unwrap();
    assert_eq!(p.profiles.len(), 4);
    let copie = p.profiles.iter().find(|x| x.name == "ARC Raiders copie").unwrap();
    assert_eq!(copie.title, "Titre A");
    assert_eq!(copie.tags, ["FPS"]);
    assert_ne!(copie.id, a);
    assert_eq!(p.active.as_deref(), Some(b.as_str()));
    assert_eq!(e.twitch.updates.lock().unwrap().len(), sent);
    let p = e.app.duplicate_profile(&a).await.unwrap();
    assert!(p.profiles.iter().any(|x| x.name == "ARC Raiders copie 2"));
    // Supprimer le profil actif est refusé ; Twitch n'est pas touché.
    assert_eq!(e.app.delete_profile(&b).await.unwrap_err().code, "profil_actif");
    assert_eq!(e.app.list_profiles().active.as_deref(), Some(b.as_str()));
    assert_eq!(e.twitch.updates.lock().unwrap().len(), sent);
    // Un autre profil choisi, il se supprime ; supprimer un autre profil laisse le profil actif.
    e.app.select_profile(&a).await.unwrap();
    let p = e.app.delete_profile(&b).await.unwrap();
    assert!(p.profiles.iter().all(|x| x.id != b));
    let copie_id = e.app.list_profiles().profiles.iter().find(|x| x.name == "ARC Raiders copie").unwrap().id.clone();
    let p = e.app.delete_profile(&copie_id).await.unwrap();
    assert_eq!(p.active.as_deref(), Some(a.as_str()));
    assert_eq!(e.app.delete_profile("zzz").await.unwrap_err().code, "profil_inconnu");
}

/// `profils.json` à deux profils, `p2` actif.
fn ecrire_deux_profils(dir: &std::path::Path) {
    std::fs::write(dir.join("profils.json"), r#"{"active":"p2","profiles":[{"id":"p1","name":"Un"},{"id":"p2","name":"Deux"}]}"#).unwrap();
}

#[tokio::test]
async fn profil_les_reglages_par_profil_sont_lus_dans_le_dossier_du_profil_actif() {
    let dir = temp_dir();
    ecrire_deux_profils(&dir);
    std::fs::write(dir.join("tchat.json"), r#"{"shown":true,"x":0.1,"y":0.2,"w":0.3,"h":0.4}"#).unwrap();
    std::fs::create_dir_all(dir.join("profils/p2")).unwrap();
    std::fs::write(dir.join("profils/p2/tchat.json"), r#"{"shown":false,"x":0.1,"y":0.2,"w":0.3,"h":0.4}"#).unwrap();
    let e = env_in(dir, Opts::default());
    assert!(!e.app.get_chat_layer().shown);
}

#[tokio::test]
async fn profil_une_retouche_s_ecrit_dans_le_dossier_du_profil_actif_seulement() {
    let dir = temp_dir();
    ecrire_deux_profils(&dir);
    let fichiers = ["scenes.json", "tchat.json", "alertes.json"];
    let avant_tchat = r#"{"shown":false,"x":0.1,"y":0.2,"w":0.3,"h":0.4}"#;
    std::fs::write(dir.join("scenes.json"), format!(r#"{{"version":2,"scenes":{FIXTURE}}}"#)).unwrap();
    std::fs::write(dir.join("tchat.json"), avant_tchat).unwrap();
    std::fs::write(dir.join("alertes.json"), r#"{"sub":true}"#).unwrap();
    let e = env_in(dir.clone(), Opts::default());
    let lire = |base: &str| fichiers.map(|f| std::fs::read(dir.join(base).join(f)).unwrap());
    let (racine, autre, actif) = (lire("."), lire("profils/p1"), lire("profils/p2"));

    e.app.save_scene(scene_dto("Nouvelle")).unwrap();
    e.app.set_chat_layer(ChatLayerDto { shown: true, x: 0.5, y: 0.5, w: 0.3, h: 0.3 }).unwrap();
    e.app.set_sub_alert(false).unwrap();

    assert_eq!(lire("."), racine, "la racine ne change pas");
    assert_eq!(lire("profils/p1"), autre, "l'autre profil ne change pas");
    for ((f, apres), avant) in fichiers.iter().zip(lire("profils/p2")).zip(actif) {
        assert_ne!(apres, avant, "{f} du profil actif");
    }
}

#[tokio::test]
async fn profil_premier_lancement_sans_profil() {
    let e = env(Opts::default());
    let p = e.app.list_profiles();
    assert!(p.active.is_some());
    assert_eq!(p.profiles.len(), 1);
    assert_eq!(active_of(&p).name, "Mon profil");
    assert!(!e.app.list_scenes().is_empty(), "les scènes par défaut sont listées");
    let enregistre = std::fs::read_to_string(e.dir.join("profils.json")).expect("profil enregistré dès le lancement");
    assert!(enregistre.contains("Mon profil"));
}

#[tokio::test]
async fn profil_dossiers_impossibles_a_preparer_les_reglages_de_la_racine_servent_avec_un_avertissement() {
    let dir = temp_dir();
    // Un fichier à la place du dossier `profils` : aucun dossier de profil ne peut être créé.
    std::fs::write(dir.join("profils"), "occupé").unwrap();
    std::fs::write(dir.join("tchat.json"), r#"{"shown":true,"x":0.1,"y":0.2,"w":0.3,"h":0.4}"#).unwrap();
    let e = env_in(dir.clone(), Opts::default());
    assert!(e.app.get_chat_layer().shown);
    let avertissement = e.app.get_status().await.warning.unwrap_or_default();
    assert!(avertissement.contains("Les profils n'ont pas pu être préparés : réglages lus et enregistrés à la racine pour cette séance."), "{avertissement}");
    e.app.set_sub_alert(false).unwrap();
    assert!(dir.join("alertes.json").is_file());
}

/// En repli, aucune place de dossier n'est libre (`profils` est un fichier) : « Nouveau profil » rend une erreur, sans
/// boucler ni rien toucher.
#[tokio::test]
async fn profil_en_repli_nouveau_profil_rend_une_erreur() {
    let dir = temp_dir();
    std::fs::write(dir.join("profils"), "occupé").unwrap();
    let e = env_in(dir.clone(), Opts::default());
    assert_eq!(e.app.create_profile().await.unwrap_err().code, "enregistrement");
    assert_eq!(e.app.list_profiles().profiles.len(), 1);
    assert_eq!(std::fs::read_to_string(dir.join("profils")).unwrap(), "occupé");
}

/// Les avertissements du démarrage (repli à la racine, profils.json mis de côté) restent affichés toute la séance :
/// ni une scène enregistrée ni un changement de profil ne les effacent.
#[tokio::test]
async fn profil_les_avertissements_du_demarrage_restent_toute_la_seance() {
    const REPLI: &str = "Les profils n'ont pas pu être préparés : réglages lus et enregistrés à la racine pour cette séance.";
    let dir = temp_dir();
    std::fs::write(dir.join("profils"), "occupé").unwrap();
    let e = env_in(dir.clone(), Opts::default());
    e.app.save_scene(scene_dto("Nouvelle")).unwrap();
    assert!(e.app.list_scenes().iter().any(|s| s.name == "Nouvelle"));
    let avertissement = e.app.get_status().await.warning.unwrap_or_default();
    assert!(avertissement.contains(REPLI), "après save_scene : {avertissement}");

    let dir = temp_dir();
    let un_illisible = r#"{"active":"p1","profiles":[{"id":"p1","name":"Un"},{"id":"p2","name":""},{"id":"p3","name":"Trois"}]}"#;
    std::fs::write(dir.join("profils.json"), un_illisible).unwrap();
    let e = env_in(dir, Opts::default());
    e.app.save_scene(scene_dto("Nouvelle")).unwrap();
    e.app.select_profile("p3").await.unwrap();
    let avertissement = e.app.get_status().await.warning.unwrap_or_default();
    assert!(avertissement.contains(PROFILS_EN_PARTIE_ILLISIBLES), "après save_scene et select_profile : {avertissement}");
}

/// Contenus des copies `profils.json.illisible-*` du dossier.
fn profils_mis_de_cote(dir: &std::path::Path) -> Vec<Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.file_name().to_string_lossy().starts_with("profils.json.illisible-"))
        .map(|e| std::fs::read(e.path()).unwrap())
        .collect()
}

const PROFILS_ILLISIBLES: &str = "Le fichier des profils était illisible : il a été mis de côté et un profil « Mon profil » a été créé.";

#[tokio::test]
async fn profil_un_fichier_des_profils_illisible_est_mis_de_cote_avec_un_avertissement() {
    // JSON invalide, fichier trop gros, et livre dont aucun profil n'est retenu : rien n'est écrasé.
    let trop_gros = format!(r#"{{"profiles":[{{"id":"p7","name":"Gros","title":"{}"}}]}}"#, "x".repeat(1024 * 1024));
    for contenu in ["{pas du json", trop_gros.as_str(), r#"{"profiles":[{"id":"p7","name":""}]}"#] {
        let dir = temp_dir();
        std::fs::write(dir.join("profils.json"), contenu).unwrap();
        let e = env_in(dir.clone(), Opts::default());
        assert!(profils_mis_de_cote(&dir) == [contenu.as_bytes().to_vec()], "copie identique mise de côté");
        assert_eq!(active_of(&e.app.list_profiles()).name, "Mon profil");
        let avertissement = e.app.get_status().await.warning.unwrap_or_default();
        assert!(avertissement.contains(PROFILS_ILLISIBLES), "{avertissement}");
    }
}

const PROFILS_EN_PARTIE_ILLISIBLES: &str = "Le fichier des profils contenait des profils illisibles : il a été mis de côté.";

#[tokio::test]
async fn profil_un_fichier_des_profils_dont_un_profil_est_illisible_est_mis_de_cote_et_les_profils_lisibles_restent() {
    let dir = temp_dir();
    // Le profil actif est lisible : le livre ne change pas, il doit pourtant être réécrit sans le profil écarté.
    let contenu = format!(
        r#"{{"active":"p3","profiles":[{{"id":"p1","name":"Un"}},{{"id":"p2","name":"{}"}},{{"id":"p3","name":"Trois"}}]}}"#,
        "x".repeat(61)
    );
    std::fs::write(dir.join("profils.json"), &contenu).unwrap();
    let e = env_in(dir.clone(), Opts::default());
    assert!(profils_mis_de_cote(&dir) == [contenu.as_bytes().to_vec()], "copie identique mise de côté");
    let p = e.app.list_profiles();
    assert_eq!(p.profiles.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Un", "Trois"]);
    assert_eq!(p.active.as_deref(), Some("p3"));
    let avertissement = e.app.get_status().await.warning.unwrap_or_default();
    assert!(avertissement.contains(PROFILS_EN_PARTIE_ILLISIBLES), "{avertissement}");
    assert!(!avertissement.contains(PROFILS_ILLISIBLES), "{avertissement}");
    // Relancé : le fichier réécrit est lisible, rien n'est mis de côté une seconde fois.
    drop(e);
    let e = env_in(dir.clone(), Opts::default());
    assert_eq!(profils_mis_de_cote(&dir).len(), 1);
    assert_eq!(e.app.list_profiles().profiles, p.profiles);
    assert_eq!(e.app.list_profiles().active.as_deref(), Some("p3"));
    assert!(!e.app.get_status().await.warning.unwrap_or_default().contains(PROFILS_EN_PARTIE_ILLISIBLES));
}

#[tokio::test]
async fn profil_un_fichier_des_profils_valide_et_inchange_n_est_ni_renomme_ni_reecrit() {
    // Avec les dossiers préparés, puis en repli à la racine (un fichier à la place du dossier `profils`).
    for repli in [false, true] {
        let dir = temp_dir();
        ecrire_deux_profils(&dir);
        if repli {
            std::fs::write(dir.join("profils"), "occupé").unwrap();
        }
        let avant = std::fs::read(dir.join("profils.json")).unwrap();
        let e = env_in(dir.clone(), Opts::default());
        assert_eq!(std::fs::read(dir.join("profils.json")).unwrap(), avant, "repli : {repli}");
        assert!(profils_mis_de_cote(&dir).is_empty());
        let avertissement = e.app.get_status().await.warning.unwrap_or_default();
        assert!(!avertissement.contains(PROFILS_ILLISIBLES), "{avertissement}");
    }
}

#[tokio::test]
async fn profil_est_relu_au_redemarrage_avec_son_profil_actif() {
    let dir = temp_dir();
    let e = env_in(dir.clone(), Opts::default());
    e.app.create_profile().await.unwrap();
    e.app.set_profile_title("Titre").await.unwrap();
    e.app.set_profile_category(Some(cat("9", "WoW"))).await.unwrap();
    e.app.set_profile_tags(vec!["MMO".into()]).await.unwrap();
    let avant = e.app.list_profiles();
    drop(e);
    let e2 = env_in(dir, Opts::default());
    let apres = e2.app.list_profiles();
    assert_eq!(apres.profiles, avant.profiles);
    assert_eq!(apres.active, avant.active);
    assert_eq!(apres.status.state, "idle", "l'état d'envoi n'est pas enregistré");
    assert!(e2.twitch.updates.lock().unwrap().is_empty(), "rien n'est envoyé au simple lancement");
}

#[tokio::test]
async fn profil_un_refus_de_twitch_dit_la_cause_et_le_profil_garde_sa_modification() {
    let e = env(Opts::default());
    e.app.create_profile().await.unwrap();
    *e.twitch.update_error.lock().unwrap() = Some(TwitchError::Other("HTTP 400 : {\"message\":\"The tag \\\"Gros\\\" is not allowed\"}".into()));
    let p = e.app.set_profile_title("Titre").await.unwrap();
    assert_eq!(active_of(&p).title, "Titre", "enregistré malgré le refus");
    assert_eq!(p.status.state, "failed");
    assert_eq!(p.status.kind.as_deref(), Some("refused"));
    let m = p.status.message.unwrap();
    assert!(m.contains("tag") && m.contains("Twitch"), "{m}");
    assert!(!m.contains(ACCESS) && !m.contains(REFRESH), "{m}");
}

#[tokio::test]
async fn profil_twitch_injoignable_dit_pourquoi_et_limite_de_debit_aussi() {
    let e = env(Opts::default());
    e.app.create_profile().await.unwrap();
    *e.twitch.update_error.lock().unwrap() = Some(TwitchError::Other("réseau : connexion refusée".into()));
    let p = e.app.set_profile_title("Titre").await.unwrap();
    assert_eq!(p.status.kind.as_deref(), Some("offline"));
    assert!(p.status.message.unwrap().contains("injoignable"));
    *e.twitch.update_error.lock().unwrap() = Some(TwitchError::RateLimited { retry_after_secs: 12 });
    let p = e.app.send_profile().await;
    assert_eq!(p.status.kind.as_deref(), Some("other"));
    assert!(p.status.message.unwrap().contains("12 s"));
    // Retour à la normale : le même envoi réussit.
    *e.twitch.update_error.lock().unwrap() = None;
    assert_eq!(e.app.send_profile().await.status.state, "sent");
}

#[tokio::test]
async fn profil_sans_le_droit_requis_demande_la_reconnexion_sans_effacer_la_connexion() {
    let server = auth_server(200).await;
    let e = env(Opts { auth_url: server.uri(), ..Opts::default() });
    e.app.create_profile().await.unwrap();
    e.twitch.update_unauthorized.store(usize::MAX, Ordering::SeqCst);
    let p = e.app.set_profile_title("Titre").await.unwrap();
    assert_eq!(p.status.state, "failed");
    assert_eq!(p.status.kind.as_deref(), Some("relogin"));
    assert!(e.store.load_token().unwrap().is_some(), "la connexion n'est pas effacée");
    assert!(e.app.get_status().await.logged_in);
    // Un seul renouvellement du jeton est tenté, puis un seul nouvel essai.
    e.twitch.update_unauthorized.store(0, Ordering::SeqCst);
    assert_eq!(e.app.send_profile().await.status.state, "sent");
}

#[tokio::test]
async fn profil_non_connecte_demande_la_connexion() {
    let e = env(Opts { logged_in: false, ..Opts::default() });
    e.app.create_profile().await.unwrap();
    let p = e.app.set_profile_title("Titre").await.unwrap();
    assert_eq!(p.status.kind.as_deref(), Some("relogin"));
    assert!(e.twitch.updates.lock().unwrap().is_empty());
}

#[tokio::test]
async fn profil_au_demarrage_du_direct_le_profil_actif_est_renvoye_sans_bloquer_le_demarrage() {
    let e = env(Opts::default());
    let _sender = e.app.spawn_profile_sender();
    e.app.create_profile().await.unwrap();
    e.app.set_profile_title("Titre du soir").await.unwrap();
    e.app.set_profile_tags(vec!["FPS".into()]).await.unwrap();
    e.twitch.updates.lock().unwrap().clear();
    // Twitch répond lentement : le direct démarre sans l'attendre.
    *e.twitch.update_delay.lock().unwrap() = Duration::from_millis(400);
    e.app.start_stream().await.unwrap();
    assert!(e.app.get_status().await.streaming);
    assert!(e.twitch.updates.lock().unwrap().is_empty(), "le démarrage n'a pas attendu Twitch");
    for _ in 0..100 {
        if !e.twitch.updates.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(*e.twitch.updates.lock().unwrap(), vec![("Titre du soir".to_string(), String::new(), vec!["FPS".to_string()])]);
    assert_eq!(e.app.list_profiles().status.state, "sent");
}

#[tokio::test]
async fn profil_un_echec_a_l_envoi_ne_bloque_jamais_le_demarrage_du_direct() {
    let e = env(Opts::default());
    let _sender = e.app.spawn_profile_sender();
    e.app.create_profile().await.unwrap();
    e.app.set_profile_title("Titre").await.unwrap();
    *e.twitch.update_error.lock().unwrap() = Some(TwitchError::Other("réseau : coupé".into()));
    e.app.start_stream().await.unwrap();
    assert!(e.app.get_status().await.streaming);
    assert_eq!(e.starts.load(Ordering::SeqCst), 1);
    for _ in 0..100 {
        if e.app.list_profiles().status.state == "failed" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(e.app.list_profiles().status.kind.as_deref(), Some("offline"));
}

#[tokio::test]
async fn profil_sans_profil_actif_le_demarrage_n_envoie_rien() {
    let e = env(Opts::default());
    let _sender = e.app.spawn_profile_sender();
    e.app.start_stream().await.unwrap();
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(e.twitch.updates.lock().unwrap().is_empty());
    assert_eq!(e.app.list_profiles().status.state, "idle");
}

#[tokio::test]
async fn profil_recherche_de_categorie_passe_par_twitch_et_la_jaquette_ne_vient_que_du_cdn_de_twitch() {
    let e = env(Opts::default());
    *e.twitch.categories.lock().unwrap() = vec![
        studio_twitch::TwitchCategory { id: "18122".into(), name: "World of Warcraft".into(), box_art_url: "https://static-cdn.jtvnw.net/ttv-boxart/18122-52x72.jpg".into() },
    ];
    let found = e.app.search_categories("world").await.unwrap();
    assert_eq!(found, vec![cat("18122", "World of Warcraft")]);
    assert_eq!(*e.twitch.searches.lock().unwrap(), vec!["world".to_string()]);
    assert!(e.app.search_categories("   ").await.unwrap().is_empty());
    assert_eq!(e.twitch.searches.lock().unwrap().len(), 1, "une recherche vide ne part pas");
    // Jaquettes : une adresse hors du CDN de Twitch n'est jamais téléchargée.
    assert_eq!(e.app.box_art("http://127.0.0.1:9/x.jpg").await, None);
    assert_eq!(e.app.box_art("https://exemple.org/ttv-boxart/1.jpg").await, None);
    assert_eq!(e.app.box_art("file:///etc/passwd").await, None);
}

#[tokio::test]
async fn profil_le_jeton_et_la_cle_n_apparaissent_dans_aucune_sortie_des_profils() {
    let e = env(Opts::default());
    e.app.create_profile().await.unwrap();
    *e.twitch.update_error.lock().unwrap() = Some(TwitchError::Other(format!("HTTP 400 : {{\"message\":\"x\"}} {ACCESS}")));
    let p = e.app.set_profile_title("Titre").await.unwrap();
    let s = format!("{p:?} {}", serde_json::to_string(&p).unwrap());
    assert!(!s.contains(ACCESS) && !s.contains(REFRESH) && !s.contains("SECRET"), "{s}");
}

#[tokio::test]
async fn profil_nouveau_profil_est_prerempli_avec_les_reglages_actuels_de_la_chaine() {
    let e = env(Opts::default());
    *e.twitch.channel.lock().unwrap() = Some(studio_twitch::TwitchChannel {
        title: "Raids du soir".into(),
        game_id: "1234".into(),
        game_name: "ARC Raiders".into(),
        tags: vec!["Français".into(), "FPS".into(), "fps".into(), "pas valide!".into()],
    });
    *e.twitch.categories.lock().unwrap() = vec![
        studio_twitch::TwitchCategory { id: "99".into(), name: "Autre".into(), box_art_url: "https://static-cdn.jtvnw.net/ttv-boxart/99-52x72.jpg".into() },
        studio_twitch::TwitchCategory { id: "1234".into(), name: "ARC Raiders".into(), box_art_url: "https://static-cdn.jtvnw.net/ttv-boxart/1234-52x72.jpg".into() },
    ];
    let p = e.app.create_profile().await.unwrap();
    let nouveau = p.profiles.iter().find(|x| Some(&x.id) == p.active.as_ref()).unwrap();
    assert_eq!(nouveau.name, "Nouveau profil");
    assert_eq!(nouveau.title, "Raids du soir");
    assert_eq!(nouveau.tags, vec!["Français".to_string(), "FPS".to_string()], "tags filtrés comme à la saisie");
    let c = nouveau.category.as_ref().unwrap();
    assert_eq!((c.id.as_str(), c.name.as_str()), ("1234", "ARC Raiders"));
    assert_eq!(c.box_art_url, "https://static-cdn.jtvnw.net/ttv-boxart/1234-52x72.jpg", "jaquette retrouvée par le nom");
    // Rien à renvoyer : la chaîne est déjà réglée ainsi.
    assert!(e.twitch.updates.lock().unwrap().is_empty());
    assert_eq!(p.status.state, "idle");
    // Enregistré dans le profil.
    assert_eq!(e.app.list_profiles().profiles.last().unwrap().title, "Raids du soir");
}

#[tokio::test]
async fn profil_nouveau_profil_sans_lecture_de_la_chaine_reste_vide_et_dit_titre_requis() {
    let e = env(Opts::default());
    let p = e.app.create_profile().await.unwrap();
    assert!(e.twitch.channel_reads.load(Ordering::SeqCst) >= 1);
    assert_eq!(p.profiles[0].title, "");
    assert_eq!(p.status.kind.as_deref(), Some("title"));
    // Chaîne sans titre : même résultat.
    *e.twitch.channel.lock().unwrap() = Some(studio_twitch::TwitchChannel { title: "  ".into(), game_id: String::new(), game_name: String::new(), tags: vec![] });
    let p = e.app.create_profile().await.unwrap();
    assert_eq!(p.status.kind.as_deref(), Some("title"));
}

#[tokio::test]
async fn profil_un_envoi_hors_ligne_est_retente_tout_seul_au_retour_du_reseau() {
    let e = env(Opts::default());
    let _sender = e.app.spawn_profile_sender();
    e.app.create_profile().await.unwrap();
    *e.twitch.update_error.lock().unwrap() = Some(TwitchError::Other("réseau : coupé".into()));
    let p = e.app.set_profile_title("Titre").await.unwrap();
    assert_eq!(p.status.kind.as_deref(), Some("offline"));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(e.app.list_profiles().status.kind.as_deref(), Some("offline"), "toujours hors ligne : rien n'est perdu");
    // Le réseau revient : l'envoi repart sans rien toucher.
    *e.twitch.update_error.lock().unwrap() = None;
    for _ in 0..100 {
        if e.app.list_profiles().status.state == "sent" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(e.app.list_profiles().status.state, "sent");
    assert_eq!(*e.twitch.updates.lock().unwrap(), vec![("Titre".to_string(), String::new(), Vec::<String>::new())]);
    // Réussi : plus aucun nouvel essai.
    let n = e.twitch.updates.lock().unwrap().len();
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(e.twitch.updates.lock().unwrap().len(), n);
}

#[tokio::test]
async fn profil_les_autres_echecs_ne_sont_pas_retentes_en_boucle() {
    let e = env(Opts::default());
    let _sender = e.app.spawn_profile_sender();
    e.app.create_profile().await.unwrap();
    *e.twitch.update_error.lock().unwrap() = Some(TwitchError::Other("HTTP 400 : {\"message\":\"tag\"}".into()));
    let p = e.app.set_profile_title("Titre").await.unwrap();
    assert_eq!(p.status.kind.as_deref(), Some("refused"));
    *e.twitch.update_error.lock().unwrap() = None;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(e.app.list_profiles().status.kind.as_deref(), Some("refused"), "un refus ne repart pas tout seul");
    assert!(e.twitch.updates.lock().unwrap().is_empty());
}

#[tokio::test]
async fn profil_apres_la_reconnexion_le_profil_est_renvoye_tout_seul() {
    let server = auth_server(200).await;
    let e = env(Opts { auth_url: server.uri(), ..Opts::default() });
    let _sender = e.app.spawn_profile_sender();
    e.app.create_profile().await.unwrap();
    e.twitch.update_unauthorized.store(usize::MAX, Ordering::SeqCst);
    let p = e.app.set_profile_title("Titre").await.unwrap();
    assert_eq!(p.status.kind.as_deref(), Some("relogin"));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(e.app.list_profiles().status.kind.as_deref(), Some("relogin"), "sans reconnexion, pas de nouvel essai");
    // L'utilisateur se reconnecte : le nouveau jeton a le droit.
    e.twitch.update_unauthorized.store(0, Ordering::SeqCst);
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("device_code=DEVICESECRET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "GRANTED", "refresh_token": "GRANTEDREFRESH", "expires_in": 14400})))
        .with_priority(1)
        .mount(&server)
        .await;
    e.app.login_start().await.unwrap();
    e.clock.advance(Duration::from_secs(6));
    assert_eq!(e.app.login_poll().await.unwrap().state, LoginState::Done);
    for _ in 0..100 {
        if e.app.list_profiles().status.state == "sent" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(e.app.list_profiles().status.state, "sent");
    assert_eq!(e.twitch.updates.lock().unwrap().len(), 1);
}

// ---------------------------------------------------------------------------------------------
// Changer de profil : tout le profil cible est appliqué, hors direct seulement

mod changement_de_profil {
    use super::*;

    /// Scène d'identifiant `id` : un écran plein cadre, puis les calques donnés.
    fn scene_de(id: &str, name: &str, kinds: Vec<ItemKindDto>) -> SceneDto {
        let mut s = scene_dto(name);
        s.id = id.into();
        s.items.extend(kinds.into_iter().map(|kind| SceneItemDto { kind, transform: TransformDto { x: 0.6, y: 0.6, w: 0.3, h: 0.3 }, mirror: false, visible: true }));
        s
    }

    /// Réglages d'un profil de test, écrits dans `profils/<id>/`.
    struct Profil {
        id: &'static str,
        scenes: Vec<SceneDto>,
        camera: &'static str,
        luminosite: i32,
        tchat: bool,
        alerte: bool,
        enchainement: &'static str,
    }

    fn profil(id: &'static str, scenes: Vec<SceneDto>) -> Profil {
        Profil { id, scenes, camera: "Cam A", luminosite: 0, tchat: false, alerte: true, enchainement: "rubans" }
    }

    /// `profils.json` (le premier profil actif) et le dossier complet de chaque profil.
    fn ecrire_profils(dir: &std::path::Path, profils: &[Profil]) {
        let liste: Vec<String> = profils.iter().map(|p| format!(r#"{{"id":"{0}","name":"Profil {0}"}}"#, p.id)).collect();
        std::fs::write(dir.join("profils.json"), format!(r#"{{"active":"{}","profiles":[{}]}}"#, profils[0].id, liste.join(","))).unwrap();
        for p in profils {
            let d = dir.join("profils").join(p.id);
            let scenes: Vec<Scene> = p.scenes.iter().cloned().map(|s| s.into_scene().unwrap()).collect();
            SceneFile::new(d.join("scenes.json")).save(&scenes).unwrap();
            let ecrire = |nom: &str, contenu: String| std::fs::write(d.join(nom), contenu).unwrap();
            ecrire("webcam.json", format!(r#"{{"name":"{}"}}"#, p.camera));
            ecrire("image-webcam.json", format!(r#"{{"cameras":{{"{}":{{"brightness":{},"contrast":0,"warmth":0,"tint":0}}}}}}"#, p.camera, p.luminosite));
            ecrire("tchat.json", format!(r#"{{"shown":{},"x":0.02,"y":0.52,"w":0.26,"h":0.44}}"#, p.tchat));
            ecrire("alertes.json", format!(r#"{{"sub":{}}}"#, p.alerte));
            ecrire("enchainement.json", format!(r#"{{"chain":"{}"}}"#, p.enchainement));
        }
    }

    /// `p1` (actif), `p2` (une scène « Raid » en plus, au raccourci F7) et `p3`, chacun avec ses propres réglages.
    fn trois_profils() -> Vec<Profil> {
        let communes = || vec![scene_de("demarrage", "Démarrage", vec![]), scene_de("jeu", "Jeu", vec![])];
        let mut raid = scene_de("raid", "Raid", vec![]);
        raid.shortcut = Some("F7".into());
        vec![
            Profil { camera: "Cam A", luminosite: 10, tchat: true, alerte: true, enchainement: "sable", ..profil("p1", communes()) },
            Profil { camera: "Cam B", luminosite: 20, tchat: false, alerte: false, enchainement: "lumiere", ..profil("p2", [communes(), vec![raid]].concat()) },
            Profil { camera: "Cam C", luminosite: 30, tchat: true, alerte: false, enchainement: "rubans", ..profil("p3", vec![scene_de("donjon", "Donjon", vec![])]) },
        ]
    }

    /// Ce que l'application montre : scènes, caméra, luminosité, tchat affiché, alerte de sub, enchaînement.
    type Etat = (Vec<String>, Option<String>, i32, bool, bool, String);

    fn etat(e: &Env) -> Etat {
        let w = e.app.list_webcams();
        (
            e.app.list_scenes().into_iter().map(|s| s.name).collect(),
            w.selected,
            w.image.brightness,
            e.app.get_chat_layer().shown,
            e.app.get_sub_alert().enabled,
            e.app.get_theme_chain().chain,
        )
    }

    fn etat_de(p: &Profil) -> Etat {
        (p.scenes.iter().map(|s| s.name.clone()).collect(), Some(p.camera.into()), p.luminosite, p.tchat, p.alerte, p.enchainement.into())
    }

    /// Ce que le moteur a reçu en dernier : caméra, luminosité, tchat affiché, enchaînement.
    type Moteur = (Option<String>, i32, bool, String);

    fn moteur(e: &Env) -> Moteur {
        (
            e.webcams.lock().unwrap().last().cloned().flatten(),
            e.images.lock().unwrap().last().map_or(0, |i| i.brightness),
            e.chat.lock().unwrap().layer_calls.last().is_some_and(|c| c.0),
            e.chain.lock().unwrap().id().to_string(),
        )
    }

    fn moteur_de(p: &Profil) -> Moteur {
        (Some(p.camera.into()), p.luminosite, p.tchat, p.enchainement.into())
    }

    /// Dernière scène mise à l'antenne par le moteur.
    fn appliquee(e: &Env) -> Option<String> {
        e.slide.lock().unwrap().iter().rev().find_map(|ev| if let studio_engine::SlideEvent::Applied(n) = ev { Some(n.clone()) } else { None })
    }

    #[tokio::test]
    async fn changer_de_profil_applique_tout_le_profil_cible() {
        let dir = temp_dir();
        let profils = trois_profils();
        ecrire_profils(&dir, &profils);
        let e = env_in(dir, Opts::default());
        e.app.apply_initial_scene();
        assert_eq!(etat(&e), etat_de(&profils[0]));
        assert_eq!(moteur(&e), moteur_de(&profils[0]));
        let p = e.app.select_profile("p2").await.unwrap();
        assert_eq!(p.active.as_deref(), Some("p2"));
        assert_eq!(etat(&e), etat_de(&profils[1]), "tout vient de p2, rien de p1");
        assert_eq!(moteur(&e), moteur_de(&profils[1]), "le moteur a reçu les réglages de p2");
        // Retour sur p1 : tout revient.
        e.app.select_profile("p1").await.unwrap();
        assert_eq!(etat(&e), etat_de(&profils[0]));
        assert_eq!(moteur(&e), moteur_de(&profils[0]));
    }

    #[tokio::test]
    async fn la_scene_affichee_garde_son_identifiant_sinon_la_premiere() {
        let dir = temp_dir();
        ecrire_profils(
            &dir,
            &[
                profil("p1", vec![scene_de("demarrage", "Démarrage", vec![]), scene_de("jeu", "Jeu", vec![])]),
                profil("p2", vec![scene_de("intro", "Intro", vec![]), scene_de("jeu", "Jeu en raid", vec![]), scene_de("raid", "Raid", vec![])]),
            ],
        );
        let e = env_in(dir, Opts::default());
        e.app.apply_initial_scene();
        e.app.apply_scene("Jeu").unwrap();
        e.app.select_profile("p2").await.unwrap();
        assert_eq!(on_air(&e).await.as_deref(), Some("Jeu en raid"), "même identifiant « jeu » dans p2");
        assert_eq!(appliquee(&e).as_deref(), Some("Jeu en raid"));
        e.app.apply_scene("Raid").unwrap();
        e.app.select_profile("p1").await.unwrap();
        assert_eq!(on_air(&e).await.as_deref(), Some("Démarrage"), "« raid » absente de p1 : sa première scène");
        assert_eq!(appliquee(&e).as_deref(), Some("Démarrage"));
    }

    #[tokio::test]
    async fn changer_en_direct_est_refuse() {
        let dir = temp_dir();
        let profils = trois_profils();
        ecrire_profils(&dir, &profils);
        let e = env_in(dir, Opts::default());
        e.app.start_stream().await.unwrap();
        let envois = e.twitch.updates.lock().unwrap().len();
        let err = e.app.select_profile("p2").await.unwrap_err();
        assert_eq!((err.code.as_str(), err.message.as_str()), ("profil_en_direct", "Changement de profil hors direct."));
        assert_eq!(e.app.list_profiles().active.as_deref(), Some("p1"));
        assert_eq!(etat(&e), etat_de(&profils[0]));
        assert_eq!(e.twitch.updates.lock().unwrap().len(), envois, "rien n'est envoyé à Twitch");
    }

    #[tokio::test]
    async fn apres_le_changement_rien_ne_joue_du_profil_precedent() {
        let dir = temp_dir();
        std::fs::create_dir_all(dir.join("musiques")).unwrap();
        std::fs::write(dir.join("musiques/intro.wav"), b"RIFF").unwrap();
        let intro = vec![ItemKindDto::Music { file: "intro.wav".into() }, ItemKindDto::Countdown { duration_secs: 300 }];
        ecrire_profils(&dir, &[profil("p1", vec![scene_de("intro", "Intro", intro)]), profil("p2", vec![scene_de("calme", "Calme", vec![])])]);
        let e = env_in(dir, Opts::default());
        e.app.apply_initial_scene();
        assert!(e.app.get_levels().music_available, "la musique de p1 joue");
        assert!(!texts(&e).is_empty(), "le compte à rebours de p1 est à l'antenne");
        e.app.select_profile("p2").await.unwrap();
        assert!(!e.app.get_levels().music_available, "plus aucune musique");
        assert!(texts(&e).is_empty(), "plus aucun compte à rebours");
        assert_eq!(appliquee(&e).as_deref(), Some("Calme"));
    }

    #[tokio::test]
    async fn camera_du_profil_cible_absente() {
        let dir = temp_dir();
        std::fs::create_dir_all(dir.join("musiques")).unwrap();
        std::fs::write(dir.join("musiques/intro.wav"), b"RIFF").unwrap();
        ecrire_profils(
            &dir,
            &[
                profil("p1", vec![scene_de("intro", "Intro", vec![ItemKindDto::Music { file: "intro.wav".into() }])]),
                Profil { camera: "Cam débranchée", ..profil("p2", vec![scene_de("camera", "Caméra", vec![ItemKindDto::Webcam])]) },
            ],
        );
        let sans_camera = || Opts { webcam: false, ..Opts::default() };
        let e = env_in(dir.clone(), sans_camera());
        e.app.apply_initial_scene();
        assert!(e.app.get_levels().music_available);
        e.app.select_profile("p2").await.expect("le changement réussit");
        assert_eq!(e.app.list_webcams().selected.as_deref(), Some("Cam débranchée"));
        assert_eq!(e.webcams.lock().unwrap().last().cloned().flatten().as_deref(), Some("Cam débranchée"), "jamais la caméra de p1");
        assert!(!e.app.get_levels().music_available, "rien de p1 ne reste à l'antenne");
        // Même avertissement qu'au lancement sur ce profil.
        let lancement = env_in(dir, sans_camera());
        lancement.app.apply_initial_scene();
        let (apres, attendu) = (e.app.get_status().await, lancement.app.get_status().await);
        assert_eq!((apres.webcam_present, apres.warning, apres.current_scene), (attendu.webcam_present, attendu.warning, attendu.current_scene));
    }

    /// Le premier changement est arrêté pendant qu'il enregistre les raccourcis de p2 : le second attend qu'il finisse,
    /// puis applique p3 en entier.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn deux_changements_simultanes_donnent_un_profil_entier() {
        let dir = temp_dir();
        let profils = trois_profils();
        ecrire_profils(&dir, &profils);
        let rec = Arc::new(Recorder::default());
        let e = env_in(dir.clone(), Opts { global_shortcuts: Some(rec.clone()), ..Opts::default() });
        e.app.apply_initial_scene();
        let (arrivee, relache) = rec.gate.arm("replace_all");
        let (a, b) = (e.app.clone(), e.app.clone());
        let premier = tokio::spawn(async move { a.select_profile("p2").await });
        arrivee.recv_timeout(Duration::from_secs(5)).expect("le premier changement enregistre les raccourcis");
        let second = tokio::spawn(async move { b.select_profile("p3").await });
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(etat(&e), etat_de(&profils[1]), "le second attend la fin du premier");
        relache.send(()).unwrap();
        let (ra, rb) = tokio::join!(premier, second);
        ra.unwrap().unwrap();
        rb.unwrap().unwrap();
        assert_eq!(e.app.list_profiles().active.as_deref(), Some("p3"));
        assert_eq!(etat(&e), etat_de(&profils[2]), "un seul profil, entier");
        assert_eq!(moteur(&e), moteur_de(&profils[2]));
        assert_eq!(appliquee(&e).as_deref(), Some("Donjon"));
        let livre: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("profils.json")).unwrap()).unwrap();
        assert_eq!(livre["active"], json!("p3"), "profils.json");
        // Une retouche s'écrit dans le dossier de ce même profil.
        e.app.set_sub_alert(true).unwrap();
        let alerte = |id: &str| std::fs::read_to_string(dir.join("profils").join(id).join("alertes.json")).unwrap();
        assert_eq!((alerte("p3"), alerte("p2")), (r#"{"sub":true}"#.to_string(), r#"{"sub":false}"#.to_string()));
    }

    #[tokio::test]
    async fn dossier_cible_disparu() {
        let dir = temp_dir();
        let profils = trois_profils();
        ecrire_profils(&dir, &profils);
        let e = env_in(dir.clone(), Opts::default());
        e.app.apply_initial_scene();
        e.app.apply_scene("Jeu").unwrap();
        std::fs::remove_dir_all(dir.join("profils/p2")).unwrap();
        let livre = std::fs::read(dir.join("profils.json")).unwrap();
        let err = e.app.select_profile("p2").await.unwrap_err();
        assert_eq!((err.code.as_str(), err.message.as_str()), ("profil_introuvable", "Le dossier de ce profil est introuvable."));
        assert_eq!(e.app.list_profiles().active.as_deref(), Some("p1"));
        assert_eq!(std::fs::read(dir.join("profils.json")).unwrap(), livre, "profils.json inchangé");
        assert_eq!(etat(&e), etat_de(&profils[0]), "p1 intact");
        assert_eq!(moteur(&e), moteur_de(&profils[0]));
        assert_eq!(on_air(&e).await.as_deref(), Some("Jeu"));
        assert_eq!(appliquee(&e).as_deref(), Some("Jeu"));
        assert!(!dir.join("profils/p2").exists(), "rien n'est recréé");
    }

    /// Enregistreur simulé des raccourcis globaux : garde le dernier ensemble reçu (scène, combinaison) ; peut être
    /// arrêté pendant un enregistrement.
    #[derive(Default)]
    struct Recorder {
        last: Mutex<Vec<(String, String)>>,
        gate: Gate,
    }

    impl GlobalShortcuts for Recorder {
        fn replace_all(&self, entries: &[studio_core::shortcut::Registration]) -> Vec<String> {
            self.gate.pass("replace_all");
            *self.last.lock().unwrap() = entries.iter().map(|e| (e.scene_id.clone(), e.plugin.clone())).collect();
            Vec::new()
        }
    }

    /// Fichiers `.url` du dossier Stream Deck, triés.
    fn raccourcis(dir: &std::path::Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir.join("raccourcis"))
            .unwrap()
            .filter_map(|x| x.ok())
            .map(|x| x.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".url"))
            .collect();
        v.sort();
        v
    }

    #[tokio::test]
    async fn raccourcis_et_stream_deck_suivent_le_profil() {
        let dir = temp_dir();
        ecrire_profils(&dir, &trois_profils());
        let rec = Arc::new(Recorder::default());
        let e = env_in(dir.clone(), Opts { global_shortcuts: Some(rec.clone()), ..Opts::default() });
        assert!(rec.last.lock().unwrap().is_empty());
        assert_eq!(raccourcis(&dir), ["Démarrage.url", "Jeu.url"]);
        e.app.select_profile("p2").await.unwrap();
        assert_eq!(*rec.last.lock().unwrap(), [("raid".to_string(), "F7".to_string())]);
        assert_eq!(raccourcis(&dir), ["Démarrage.url", "Jeu.url", "Raid.url"]);
        e.app.select_profile("p1").await.unwrap();
        assert!(rec.last.lock().unwrap().is_empty());
        assert_eq!(raccourcis(&dir), ["Démarrage.url", "Jeu.url"]);
    }

    /// Une retouche arrêtée dans son appel au moteur pendant qu'un changement de profil part : elle s'écrit dans le
    /// dossier du profil où elle a été faite, jamais dans celui du profil cible, qui garde tous ses réglages.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn une_retouche_pendant_un_changement_s_ecrit_dans_le_dossier_de_son_profil() {
        type Retouche = fn(&AppCore);
        type Relue = fn(&AppCore) -> String;
        let cas: [(&'static str, &str, Retouche, Relue, &str); 4] = [
            (
                "set_chat_layer",
                "tchat.json",
                |a| a.set_chat_layer(ChatLayerDto { shown: true, x: 0.4, y: 0.1, w: 0.3, h: 0.3 }).unwrap(),
                |a| a.get_chat_layer().x.to_string(),
                "0.4",
            ),
            ("set_theme_chain", "enchainement.json", |a| a.set_theme_chain("rubans").unwrap(), |a| a.get_theme_chain().chain, "rubans"),
            ("set_webcam_image", "image-webcam.json", |a| a.set_webcam_image(33, 0, 0, 0).unwrap(), |a| a.list_webcams().image.brightness.to_string(), "33"),
            ("set_webcam_device", "webcam.json", |a| a.set_webcam(Some("Cam Z".into())).unwrap(), |a| a.list_webcams().selected.unwrap_or_default(), "Cam Z"),
        ];
        let profils = trois_profils();
        for (appel, fichier, retouche, relue, valeur) in cas {
            let dir = temp_dir();
            ecrire_profils(&dir, &profils);
            let e = env_in(dir.clone(), Opts::default());
            let lire = |id: &str| std::fs::read_to_string(dir.join("profils").join(id).join(fichier)).unwrap();
            let (avant_p1, avant_p2) = (lire("p1"), lire("p2"));
            let (arrivee, relache) = e.gate.arm(appel);
            let app = e.app.clone();
            let fil = std::thread::spawn(move || retouche(&app));
            arrivee.recv_timeout(Duration::from_secs(5)).expect("la retouche atteint le moteur");
            let app = e.app.clone();
            let changement = tokio::spawn(async move { app.select_profile("p2").await });
            // Le changement part pendant que la retouche est arrêtée.
            std::thread::sleep(Duration::from_millis(200));
            relache.send(()).unwrap();
            fil.join().unwrap();
            changement.await.unwrap().unwrap();
            assert_ne!(lire("p1"), avant_p1, "{appel} : écrite dans le dossier de p1, où elle a été faite");
            assert_eq!(lire("p2"), avant_p2, "{appel} : le dossier de p2 n'est pas touché");
            assert_eq!(etat(&e), etat_de(&profils[1]), "{appel} : p2 garde tous ses réglages");
            e.app.select_profile("p1").await.unwrap();
            assert_eq!(relue(&e.app), valeur, "{appel} : p1 a gardé la retouche");
        }
    }

    /// Supprimer la scène à l'antenne affiche d'abord sa voisine : un changement de profil part pendant ce temps. La
    /// scène de même nom et de même rang du profil cible n'est pas supprimée.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn une_suppression_de_scene_pendant_un_changement_ne_touche_pas_le_profil_cible() {
        let dir = temp_dir();
        let profils = trois_profils();
        ecrire_profils(&dir, &profils);
        let e = env_in(dir.clone(), Opts::default());
        e.app.apply_initial_scene();
        let scenes = |id: &str| std::fs::read_to_string(dir.join("profils").join(id).join("scenes.json")).unwrap();
        let (avant_p1, avant_p2) = (scenes("p1"), scenes("p2"));
        let (arrivee, relache) = e.gate.arm("apply_scene");
        let app = e.app.clone();
        let fil = std::thread::spawn(move || app.delete_scene("Démarrage"));
        arrivee.recv_timeout(Duration::from_secs(5)).expect("la voisine part à l'antenne");
        let app = e.app.clone();
        let changement = tokio::spawn(async move { app.select_profile("p2").await });
        std::thread::sleep(Duration::from_millis(200));
        relache.send(()).unwrap();
        assert_eq!(fil.join().unwrap().unwrap_err().code, "scene_inconnue", "la scène visée n'est plus dans le profil actif");
        changement.await.unwrap().unwrap();
        assert_eq!(scenes("p2"), avant_p2, "le dossier de p2 n'est pas touché");
        assert_eq!(scenes("p1"), avant_p1);
        assert_eq!(etat(&e), etat_de(&profils[1]));
    }

    /// Un enregistrement de la scène à l'antenne est arrêté pendant qu'il enregistre les raccourcis : le changement de
    /// profil attend qu'il ait fini (raccourcis et antenne compris), puis rien de p1 ne reste.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn un_enregistrement_de_scene_pendant_un_changement_se_termine_avant_lui() {
        let dir = temp_dir();
        ecrire_profils(
            &dir,
            &[
                Profil { enchainement: "sable", ..profil("p1", vec![scene_de("demarrage", "Démarrage", vec![]), scene_de("jeu", "Jeu", vec![])]) },
                Profil { enchainement: "lumiere", ..profil("p2", vec![scene_de("intro", "Intro", vec![]), scene_de("raid", "Raid", vec![])]) },
            ],
        );
        let rec = Arc::new(Recorder::default());
        let e = env_in(dir.clone(), Opts { global_shortcuts: Some(rec.clone()), ..Opts::default() });
        e.app.apply_initial_scene();
        let mut demarrage = e.app.list_scenes().remove(0);
        demarrage.shortcut = Some("F8".into());
        let (arrivee, relache) = rec.gate.arm("replace_all");
        let app = e.app.clone();
        let fil = std::thread::spawn(move || app.save_scene(demarrage));
        arrivee.recv_timeout(Duration::from_secs(5)).expect("l'enregistrement met les raccourcis à jour");
        let app = e.app.clone();
        let changement = tokio::spawn(async move { app.select_profile("p2").await });
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(e.app.get_theme_chain().chain, "sable", "le changement attend la fin de l'enregistrement");
        relache.send(()).unwrap();
        fil.join().unwrap().unwrap();
        changement.await.unwrap().unwrap();
        assert!(std::fs::read_to_string(dir.join("profils/p1/scenes.json")).unwrap().contains("F8"), "enregistrée dans p1");
        assert!(rec.last.lock().unwrap().is_empty(), "les raccourcis sont ceux de p2");
        assert_eq!(raccourcis(&dir), ["Intro.url", "Raid.url"]);
        assert_eq!(on_air(&e).await.as_deref(), Some("Intro"));
        assert_eq!(appliquee(&e).as_deref(), Some("Intro"));
    }

    /// « Nouveau profil », « Dupliquer » et « Supprimer » : les dossiers des profils.
    mod gestion_des_profils {
        use super::*;

        fn ids(p: &ProfilesDto) -> Vec<String> {
            p.profiles.iter().map(|x| x.id.clone()).collect()
        }

        fn ids_de_scene(e: &Env) -> Vec<String> {
            e.app.list_scenes().into_iter().map(|s| s.id).collect()
        }

        #[tokio::test]
        async fn nouveau_profil_part_des_scenes_livrees_et_devient_actif() {
            let neuf = env(Opts::default());
            let e = env(Opts::default());
            e.app.apply_initial_scene();
            e.app.save_scene(scene_dto("Raid")).unwrap();
            e.app.set_sub_alert(false).unwrap();
            let p1 = || std::fs::read(e.dir.join("profils/p1/scenes.json")).unwrap();
            let avant = p1();

            let p = e.app.create_profile().await.unwrap();

            assert_eq!(p.active.as_deref(), Some("p2"));
            assert_eq!(e.app.list_scenes(), neuf.app.list_scenes(), "les scènes d'un premier lancement");
            assert!(e.app.get_sub_alert().enabled, "réglages par défaut");
            assert_eq!(p.status.kind.as_deref(), Some("title"), "envoyé comme un profil choisi");
            // Une retouche s'écrit dans son dossier, pas dans celui du profil quitté.
            e.app.save_scene(scene_dto("Donjon")).unwrap();
            assert!(std::fs::read_to_string(e.dir.join("profils/p2/scenes.json")).unwrap().contains("Donjon"));
            assert_eq!(p1(), avant, "p1 n'est pas touché");
        }

        #[tokio::test]
        async fn nouveau_profil_en_direct_n_est_pas_active() {
            let e = env(Opts::default());
            e.app.apply_initial_scene();
            e.app.save_scene(scene_dto("Raid")).unwrap();
            *e.twitch.channel.lock().unwrap() = Some(studio_twitch::TwitchChannel {
                title: "Raids du soir".into(),
                game_id: String::new(),
                game_name: String::new(),
                tags: vec![],
            });
            e.app.start_stream().await.unwrap();
            let scenes = e.app.list_scenes();

            let p = e.app.create_profile().await.unwrap();

            assert_eq!(p.active.as_deref(), Some("p1"), "le profil à l'antenne reste actif");
            assert_eq!(e.app.list_scenes(), scenes, "rien ne change à l'antenne");
            let nouveau = p.profiles.iter().find(|x| x.id == "p2").expect("créé");
            assert_eq!((nouveau.name.as_str(), nouveau.title.as_str()), ("Nouveau profil", "Raids du soir"), "prérempli");
            assert_eq!(p.profiles.iter().find(|x| x.id == "p1").unwrap().title, "", "le profil actif n'est pas rempli");
            assert!(e.dir.join("profils/p2").is_dir());
            assert!(e.twitch.updates.lock().unwrap().is_empty(), "aucun envoi à Twitch");
            assert_eq!(p.status.state, "idle");
            // Sans lecture de la chaîne non plus : aucun envoi, l'état ne change pas.
            *e.twitch.channel.lock().unwrap() = None;
            let p = e.app.create_profile().await.unwrap();
            assert_eq!(p.status.state, "idle");
            assert!(e.twitch.updates.lock().unwrap().is_empty());
        }

        #[tokio::test]
        async fn dupliquer_copie_le_dossier_et_garde_les_identifiants() {
            let dir = temp_dir();
            ecrire_profils(&dir, &trois_profils());
            let e = env_in(dir.clone(), Opts::default());

            let p = e.app.duplicate_profile("p2").await.unwrap();

            assert_eq!(ids(&p), ["p1", "p2", "p3", "p4"]);
            assert_eq!(p.active.as_deref(), Some("p1"), "la copie n'est pas active");
            for f in ["scenes.json", "webcam.json", "image-webcam.json", "tchat.json", "alertes.json", "enchainement.json"] {
                let lire = |id: &str| std::fs::read(dir.join("profils").join(id).join(f)).unwrap();
                assert_eq!(lire("p4"), lire("p2"), "{f}");
            }
            e.app.select_profile("p2").await.unwrap();
            let source = ids_de_scene(&e);
            e.app.select_profile("p4").await.unwrap();
            assert_eq!(ids_de_scene(&e), source);
            assert_eq!(source, ["demarrage", "jeu", "raid"]);
        }

        #[tokio::test]
        async fn dupliquer_un_profil_sans_dossier_est_refuse() {
            let dir = temp_dir();
            ecrire_profils(&dir, &trois_profils());
            let e = env_in(dir.clone(), Opts::default());
            std::fs::remove_dir_all(dir.join("profils/p2")).unwrap();
            let livre = std::fs::read(dir.join("profils.json")).unwrap();
            assert_eq!(e.app.duplicate_profile("p2").await.unwrap_err().code, "profil_introuvable");
            assert_eq!(e.app.list_profiles().profiles.len(), 3);
            assert_eq!(std::fs::read(dir.join("profils.json")).unwrap(), livre);
        }

        #[tokio::test]
        async fn supprimer_le_profil_actif_est_refuse() {
            let dir = temp_dir();
            ecrire_profils(&dir, &trois_profils());
            let e = env_in(dir.clone(), Opts::default());
            let livre = std::fs::read(dir.join("profils.json")).unwrap();
            let err = e.app.delete_profile("p1").await.unwrap_err();
            assert_eq!((err.code.as_str(), err.message.as_str()), ("profil_actif", "Choisis un autre profil avant de supprimer celui-ci."));
            let p = e.app.list_profiles();
            assert_eq!(ids(&p), ["p1", "p2", "p3"]);
            assert_eq!(p.active.as_deref(), Some("p1"));
            assert!(dir.join("profils/p1/scenes.json").is_file());
            assert_eq!(std::fs::read(dir.join("profils.json")).unwrap(), livre);
        }

        #[tokio::test]
        async fn supprimer_un_autre_profil_retire_son_dossier() {
            let dir = temp_dir();
            ecrire_profils(&dir, &trois_profils());
            let e = env_in(dir.clone(), Opts::default());
            let p = e.app.delete_profile("p2").await.unwrap();
            assert_eq!(ids(&p), ["p1", "p3"]);
            assert_eq!(p.active.as_deref(), Some("p1"));
            assert!(!dir.join("profils/p2").exists());
            assert!(dir.join("profils/p3").is_dir());
            // Dossier déjà absent (supprimé à la main), et pendant un direct : la suppression réussit.
            std::fs::remove_dir_all(dir.join("profils/p3")).unwrap();
            e.app.start_stream().await.unwrap();
            assert_eq!(ids(&e.app.delete_profile("p3").await.unwrap()), ["p1"]);
        }

        /// Un dossier laissé par un profil qui n'est plus dans le livre n'est ni repris ni écrasé.
        #[tokio::test]
        async fn un_nouveau_profil_ne_reprend_jamais_un_dossier_existant() {
            let e = env(Opts::default());
            let reste = |id: &str| e.dir.join("profils").join(id).join("tchat.json");
            for id in ["p2", "p3", "p5"] {
                std::fs::create_dir_all(e.dir.join("profils").join(id)).unwrap();
                std::fs::write(reste(id), "reste").unwrap();
            }
            let p = e.app.create_profile().await.unwrap();
            assert_eq!(p.active.as_deref(), Some("p4"));
            let p = e.app.duplicate_profile("p1").await.unwrap();
            assert_eq!(ids(&p), ["p1", "p4", "p6"]);
            for id in ["p2", "p3", "p5"] {
                assert_eq!(std::fs::read_to_string(reste(id)).unwrap(), "reste", "{id}");
            }
        }

        /// Les copies d'un profil au nom de 60 caractères gardent des noms valables : relues au lancement suivant,
        /// avec leur dossier, même la copie active.
        #[tokio::test]
        async fn dupliquer_deux_fois_un_profil_au_nom_de_soixante_caracteres() {
            let e = env(Opts::default());
            let long = "N".repeat(60);
            e.app.rename_profile("p1", &long).await.unwrap();
            e.app.duplicate_profile("p1").await.unwrap();
            e.app.duplicate_profile("p1").await.unwrap();
            let avant = e.app.select_profile("p3").await.unwrap();
            assert_eq!(ids(&avant), ["p1", "p2", "p3"]);
            let dir = e.dir.clone();
            drop(e);

            let e = env_in(dir.clone(), Opts::default());

            let apres = e.app.list_profiles();
            assert_eq!(apres.profiles, avant.profiles);
            assert_eq!(apres.active.as_deref(), Some("p3"));
            for p in &apres.profiles {
                assert!(p.name.chars().count() <= 60, "{} : {} caractères", p.name, p.name.chars().count());
                assert!(dir.join("profils").join(&p.id).is_dir(), "dossier de {}", p.id);
            }
            assert!(profils_mis_de_cote(&dir).is_empty());
            e.app.select_profile("p2").await.unwrap();
        }

        #[tokio::test]
        async fn nom_avec_barre_oblique() {
            let e = env(Opts::default());
            e.app.rename_profile("p1", "WoW : Raid/Mythique").await.unwrap();
            let p = e.app.duplicate_profile("p1").await.unwrap();
            assert_eq!(p.profiles[1].name, "WoW : Raid/Mythique copie");
            e.app.select_profile("p2").await.unwrap();
            e.app.set_sub_alert(false).unwrap();
            assert!(e.dir.join("profils/p2/alertes.json").is_file());
            e.app.create_profile().await.unwrap();
            let mut dossiers: Vec<String> =
                std::fs::read_dir(e.dir.join("profils")).unwrap().map(|d| d.unwrap().file_name().to_string_lossy().into_owned()).collect();
            dossiers.sort();
            assert_eq!(dossiers, ["p1", "p2", "p3"]);
        }

        /// La suppression du profil en train d'être choisi attend la fin du changement, puis est refusée : l'actif ne
        /// désigne jamais un profil supprimé.
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn une_suppression_pendant_un_changement_de_profil_ne_supprime_pas_le_profil_choisi() {
            let dir = temp_dir();
            let profils = trois_profils();
            ecrire_profils(&dir, &profils);
            let rec = Arc::new(Recorder::default());
            let e = env_in(dir.clone(), Opts { global_shortcuts: Some(rec.clone()), ..Opts::default() });
            let (arrivee, relache) = rec.gate.arm("replace_all");
            let (a, b) = (e.app.clone(), e.app.clone());
            let changement = tokio::spawn(async move { a.select_profile("p2").await });
            arrivee.recv_timeout(Duration::from_secs(5)).expect("le changement enregistre les raccourcis");
            let suppression = tokio::spawn(async move { b.delete_profile("p2").await });
            std::thread::sleep(Duration::from_millis(200));
            let attend = !suppression.is_finished();
            relache.send(()).unwrap();
            changement.await.unwrap().unwrap();
            let supprime = suppression.await.unwrap();
            let p = e.app.list_profiles();
            assert!(p.profiles.iter().any(|x| Some(&x.id) == p.active.as_ref()), "actif {:?} parmi {:?}", p.active, ids(&p));
            assert!(attend, "la suppression attend la fin du changement");
            assert_eq!(supprime.unwrap_err().code, "profil_actif");
            assert_eq!(p.active.as_deref(), Some("p2"));
            assert!(dir.join("profils/p2/scenes.json").is_file());
        }

        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn creer_et_dupliquer_attendent_la_fin_d_un_changement_de_profil() {
            let dir = temp_dir();
            ecrire_profils(&dir, &trois_profils());
            let rec = Arc::new(Recorder::default());
            let e = env_in(dir.clone(), Opts { global_shortcuts: Some(rec.clone()), ..Opts::default() });
            let (arrivee, relache) = rec.gate.arm("replace_all");
            let (a, b, c) = (e.app.clone(), e.app.clone(), e.app.clone());
            let changement = tokio::spawn(async move { a.select_profile("p2").await });
            arrivee.recv_timeout(Duration::from_secs(5)).expect("le changement enregistre les raccourcis");
            let copie = tokio::spawn(async move { b.duplicate_profile("p1").await });
            let nouveau = tokio::spawn(async move { c.create_profile().await });
            std::thread::sleep(Duration::from_millis(200));
            let attendent = !copie.is_finished() && !nouveau.is_finished() && e.app.list_profiles().profiles.len() == 3;
            relache.send(()).unwrap();
            changement.await.unwrap().unwrap();
            copie.await.unwrap().unwrap();
            nouveau.await.unwrap().unwrap();
            assert!(attendent, "ils attendent la fin du changement");
            let p = e.app.list_profiles();
            assert_eq!(p.profiles.len(), 5);
            assert_eq!(p.profiles.iter().find(|x| Some(&x.id) == p.active.as_ref()).unwrap().name, "Nouveau profil");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Alerte de sub (vidéo, pseudo dessiné à l'exécution, file d'attente, interrupteur)

/// Largeur et hauteur d'un PNG (en-tête IHDR).
fn png_size(path: &std::path::Path) -> (u32, u32) {
    let b = std::fs::read(path).unwrap();
    assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n");
    (u32::from_be_bytes(b[16..20].try_into().unwrap()), u32::from_be_bytes(b[20..24].try_into().unwrap()))
}

fn alert_plays(e: &Env) -> usize {
    e.alert.lock().unwrap().plays.len()
}

fn alert_names(e: &Env) -> Vec<Option<PathBuf>> {
    e.alert.lock().unwrap().names.clone()
}

fn tick_alerts_to(e: &Env, ms: u64, from: &mut u64) {
    e.clock.advance(Duration::from_millis(ms - *from));
    *from = ms;
    e.app.tick_alerts();
}

#[tokio::test]
async fn le_moteur_recoit_la_geometrie_de_l_alerte_livree() {
    let e = env(Opts::default());
    let (grid, rect) = e.alert.lock().unwrap().layout.unwrap();
    assert_eq!((grid.w, grid.h, rect.x, rect.y, rect.w, rect.h), (240, 135, 30, 40, 180, 45));
    assert_eq!(e.app.get_sub_alert(), studio_app::SubAlertDto { enabled: true, available: true, reconnect_required: false });
}

#[tokio::test]
async fn tester_joue_la_video_puis_pose_et_retire_le_pseudo_aux_instants_du_manifeste() {
    let e = env(Opts::default());
    e.app.test_sub_alert().unwrap();
    // Rien ne part avant le premier tic.
    assert_eq!(alert_plays(&e), 0);
    let mut ms = 0;
    tick_alerts_to(&e, 0, &mut ms);
    assert_eq!(alert_plays(&e), 1);
    assert!(e.alert.lock().unwrap().plays[0].ends_with("alertes/sub/alerte.webm"));
    tick_alerts_to(&e, 749, &mut ms);
    assert!(alert_names(&e).is_empty());
    tick_alerts_to(&e, 750, &mut ms);
    let names = alert_names(&e);
    assert_eq!(names.len(), 1);
    // L'image du pseudo fait la taille du cartouche en 16/9 : 180 x 45 gros pixels de 8 pixels.
    assert_eq!(png_size(names[0].as_ref().unwrap()), (1440, 360));
    tick_alerts_to(&e, 5969, &mut ms);
    assert_eq!(alert_names(&e).len(), 1);
    tick_alerts_to(&e, 5970, &mut ms);
    assert_eq!(alert_names(&e).last(), Some(&None));
    tick_alerts_to(&e, 6900, &mut ms);
    assert_eq!(alert_names(&e).len(), 2);
    assert_eq!(alert_plays(&e), 1);
}

#[tokio::test]
async fn le_pseudo_est_dessine_a_la_taille_reelle_de_chaque_format() {
    for (format, taille) in [("21:9", (1440, 360)), ("4:3", (1080, 270))] {
        let e = env(Opts::default());
        e.app.set_output_format(format).unwrap();
        e.app.test_sub_alert().unwrap();
        let mut ms = 0;
        tick_alerts_to(&e, 0, &mut ms);
        tick_alerts_to(&e, 750, &mut ms);
        let image = alert_names(&e)[0].clone().unwrap();
        assert_eq!(png_size(&image), taille, "format {format}");
    }
}

#[tokio::test]
async fn trois_tests_de_suite_s_enchainent_sans_jamais_se_chevaucher() {
    let e = env(Opts::default());
    for _ in 0..3 {
        e.app.test_sub_alert().unwrap();
    }
    let mut ms = 0;
    tick_alerts_to(&e, 0, &mut ms);
    assert_eq!(alert_plays(&e), 1);
    // Pendant la première, les autres attendent.
    tick_alerts_to(&e, 3000, &mut ms);
    assert_eq!(alert_plays(&e), 1);
    tick_alerts_to(&e, 6900, &mut ms);
    tick_alerts_to(&e, 7199, &mut ms);
    assert_eq!(alert_plays(&e), 1);
    tick_alerts_to(&e, 7200, &mut ms);
    assert_eq!(alert_plays(&e), 2);
    // Les deux images du pseudo alternent : jamais le fichier que libobs peut encore lire.
    tick_alerts_to(&e, 7200 + 750, &mut ms);
    tick_alerts_to(&e, 7200 + 5970, &mut ms);
    tick_alerts_to(&e, 14100, &mut ms);
    tick_alerts_to(&e, 14400, &mut ms);
    assert_eq!(alert_plays(&e), 3);
    let posees: Vec<PathBuf> = alert_names(&e).into_iter().flatten().collect();
    assert_eq!(posees.len(), 2);
    assert_ne!(posees[0], posees[1]);
}

#[tokio::test]
async fn l_interrupteur_coupe_refuse_l_essai_vide_la_file_et_se_relit_apres_redemarrage() {
    let e = env(Opts::default());
    e.app.test_sub_alert().unwrap();
    e.app.test_sub_alert().unwrap();
    let mut ms = 0;
    tick_alerts_to(&e, 0, &mut ms);
    e.app.set_sub_alert(false).unwrap();
    assert_eq!(e.app.get_sub_alert().enabled, false);
    assert_eq!(e.app.test_sub_alert().unwrap_err().code, "alerte_coupee");
    assert!(!e.app.trigger_sub_alert("A", "NOUVEAU SUB"));
    // L'alerte en cours se termine (pseudo posé puis retiré), la suivante est abandonnée.
    tick_alerts_to(&e, 750, &mut ms);
    tick_alerts_to(&e, 5970, &mut ms);
    tick_alerts_to(&e, 6900, &mut ms);
    tick_alerts_to(&e, 8000, &mut ms);
    assert_eq!(alert_plays(&e), 1);
    assert_eq!(alert_names(&e).len(), 2);
    // Relance sur les mêmes fichiers : toujours coupée.
    let e2 = env_in(e.dir.clone(), Opts::default());
    assert_eq!(e2.app.get_sub_alert().enabled, false);
    e2.app.set_sub_alert(true).unwrap();
    let e3 = env_in(e.dir.clone(), Opts::default());
    assert_eq!(e3.app.get_sub_alert().enabled, true);
}

#[tokio::test]
async fn un_moteur_qui_refuse_la_video_abandonne_l_alerte_sans_poser_de_pseudo() {
    let e = env(Opts::default());
    e.alert.lock().unwrap().refuse = true;
    e.app.test_sub_alert().unwrap();
    e.app.test_sub_alert().unwrap();
    let mut ms = 0;
    tick_alerts_to(&e, 0, &mut ms);
    // La première est abandonnée, la suivante repart tout de suite (elle est refusée aussi), la file se vide.
    tick_alerts_to(&e, 20, &mut ms);
    tick_alerts_to(&e, 2000, &mut ms);
    assert_eq!(alert_plays(&e), 0);
    assert!(alert_names(&e).is_empty());
    e.alert.lock().unwrap().refuse = false;
    e.app.test_sub_alert().unwrap();
    tick_alerts_to(&e, 2020, &mut ms);
    assert_eq!(alert_plays(&e), 1);
}

#[tokio::test]
async fn le_pseudo_est_mis_en_forme_avant_le_dessin() {
    let e = env(Opts::default());
    assert!(e.app.trigger_sub_alert("Ninja_Panda", "Resub 3 mois"));
    let mut ms = 0;
    tick_alerts_to(&e, 0, &mut ms);
    tick_alerts_to(&e, 750, &mut ms);
    let image = alert_names(&e)[0].clone().unwrap();
    // 11 caractères : 2 gros pixels par point, comme le décide `nick_scale` ; l'image reste celle du cartouche entier.
    assert_eq!(png_size(&image), (1440, 360));
}

// ---------- Alerte de sub : annonces venues de Twitch ----------

fn sub_notice(display: &str, kind: studio_core::alert::SubKind) -> studio_twitch::SubSignal {
    studio_twitch::SubSignal::Notice(studio_core::alert::SubNotice {
        display_name: display.into(),
        login: display.to_lowercase(),
        kind,
    })
}

/// Attend que l'écouteur des subs ait mis l'alerte en file (puis la joue au premier tic).
async fn wait_pending(e: &Env, expected: usize) {
    for _ in 0..200 {
        if e.app.pending_sub_alerts() == expected {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("file d'alertes attendue : {expected}, vue : {}", e.app.pending_sub_alerts());
}

#[tokio::test]
async fn un_sub_recu_de_twitch_declenche_l_alerte_comme_le_bouton_tester() {
    use studio_core::alert::SubKind;
    let e = env(Opts::default());
    let listener = e.app.spawn_sub_alerts();
    let state = e.app.chat_state();
    studio_chat_server::publish_sub(&state, sub_notice("Alice", SubKind::New));
    wait_pending(&e, 1).await;
    let mut ms = 0;
    tick_alerts_to(&e, 0, &mut ms);
    assert_eq!(alert_plays(&e), 1);
    tick_alerts_to(&e, 750, &mut ms);
    // Même cartouche à la taille réelle que l'essai : 180 x 45 gros pixels de 8 pixels en 16/9.
    assert_eq!(png_size(alert_names(&e)[0].as_ref().unwrap()), (1440, 360));
    listener.abort();
}

#[tokio::test]
async fn les_subs_en_rafale_se_suivent_sans_se_chevaucher_et_la_file_est_bornee() {
    use studio_core::alert::SubKind;
    let e = env(Opts::default());
    let listener = e.app.spawn_sub_alerts();
    let state = e.app.chat_state();
    for i in 0..30 {
        studio_chat_server::publish_sub(&state, sub_notice(&format!("V{i}"), SubKind::Resub { months: i + 1 }));
    }
    // 20 en file au plus (le reste est ignoré), la première part au premier tic.
    for _ in 0..200 {
        if e.app.pending_sub_alerts() >= studio_core::alert::MAX_QUEUE {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(e.app.pending_sub_alerts(), studio_core::alert::MAX_QUEUE);
    let mut ms = 0;
    tick_alerts_to(&e, 0, &mut ms);
    tick_alerts_to(&e, 6000, &mut ms);
    assert_eq!(alert_plays(&e), 1, "une seule vidéo à la fois");
    tick_alerts_to(&e, 6900, &mut ms);
    assert_eq!(alert_plays(&e), 1, "pas avant la pause");
    tick_alerts_to(&e, 7200, &mut ms);
    tick_alerts_to(&e, 7220, &mut ms);
    assert_eq!(alert_plays(&e), 2, "la suivante part après la fin et la pause");
    listener.abort();
}

#[tokio::test]
async fn l_interrupteur_coupe_ignore_les_subs_de_twitch() {
    use studio_core::alert::SubKind;
    let e = env(Opts::default());
    let listener = e.app.spawn_sub_alerts();
    e.app.set_sub_alert(false).unwrap();
    studio_chat_server::publish_sub(&e.app.chat_state(), sub_notice("Alice", SubKind::New));
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut ms = 0;
    tick_alerts_to(&e, 0, &mut ms);
    assert_eq!(alert_plays(&e), 0);
    assert_eq!(e.app.pending_sub_alerts(), 0);
    listener.abort();
}

#[tokio::test]
async fn un_scope_manquant_se_lit_dans_l_etat_de_la_ligne_et_disparait_quand_les_subs_reviennent() {
    use studio_twitch::{SubFeed, SubSignal};
    let e = env(Opts::default());
    assert!(!e.app.get_sub_alert().reconnect_required, "rien de signalé au départ");
    let state = e.app.chat_state();
    studio_chat_server::publish_sub(&state, SubSignal::Feed(SubFeed::ReconnectRequired));
    let dto = e.app.get_sub_alert();
    assert!(dto.reconnect_required);
    assert!(dto.enabled && dto.available, "le reste de la ligne ne change pas");
    // Le bouton Tester reste utilisable : seul l'envoi des subs de Twitch manque.
    e.app.test_sub_alert().unwrap();
    studio_chat_server::publish_sub(&state, SubSignal::Feed(SubFeed::Failed));
    assert!(!e.app.get_sub_alert().reconnect_required, "une autre panne n'invite pas à se reconnecter");
    studio_chat_server::publish_sub(&state, SubSignal::Feed(SubFeed::Active));
    assert!(!e.app.get_sub_alert().reconnect_required);
}

#[tokio::test]
async fn aucun_sub_ne_declenche_rien_sans_alerte_installee() {
    use studio_core::alert::SubKind;
    let dir = temp_dir();
    let e = env_in(dir, Opts { no_alert: true, ..Opts::default() });
    let listener = e.app.spawn_sub_alerts();
    studio_chat_server::publish_sub(&e.app.chat_state(), sub_notice("Alice", SubKind::New));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(e.app.pending_sub_alerts(), 0);
    listener.abort();
}

// ---------------------------------------------------------------------------------------------
// Taille du texte du tchat à l'antenne (cahier 2026-12-15) et touche Stream Deck du tchat

fn full(shown: bool, scale: Option<f64>) -> ChatLayerFullDto {
    ChatLayerFullDto { layer: ChatLayerDto { shown, x: 0.1, y: 0.2, w: 0.3, h: 0.4 }, text_scale: scale }
}

#[test]
fn le_dto_complet_du_tchat_se_lit_avec_ou_sans_la_taille_du_texte() {
    let a: ChatLayerFullDto = serde_json::from_str(r#"{"shown":true,"x":0.1,"y":0.2,"w":0.3,"h":0.4}"#).unwrap();
    assert_eq!(a.text_scale, None);
    assert_eq!(a.layer, ChatLayerDto { shown: true, x: 0.1, y: 0.2, w: 0.3, h: 0.4 });
    let b: ChatLayerFullDto = serde_json::from_str(r#"{"shown":false,"x":0.1,"y":0.2,"w":0.3,"h":0.4,"textScale":150}"#).unwrap();
    assert_eq!(b.text_scale, Some(150.0));
    let v = serde_json::to_value(full(true, Some(125.0))).unwrap();
    assert_eq!(v["textScale"], json!(125.0));
    assert_eq!(v["shown"], json!(true));
    assert!(v.get("layer").is_none(), "la boîte est aplatie");
}

#[tokio::test]
async fn la_taille_du_texte_du_tchat_vaut_100_par_defaut_et_rien_n_est_ecrit() {
    let e = env(Opts::default());
    assert_eq!(e.app.get_chat_text_scale(), 100);
    assert_eq!(e.app.get_chat_layer_full().text_scale, Some(100.0));
    assert!(!e.dir.join("profils/p1/tchat.json").exists());
}

#[tokio::test]
async fn la_taille_du_texte_est_bornee_au_pas_enregistree_et_relue() {
    let e = env(Opts::default());
    e.app.set_chat_layer_full(full(true, Some(150.0))).unwrap();
    assert_eq!(e.app.get_chat_text_scale(), 150);
    let v: Value = serde_json::from_str(&std::fs::read_to_string(e.dir.join("profils/p1/tchat.json")).unwrap()).unwrap();
    assert_eq!((v["shown"].clone(), v["textScale"].clone()), (json!(true), json!(150)));
    assert_eq!(e.app.get_chat_layer(), ChatLayerDto { shown: true, x: 0.1, y: 0.2, w: 0.3, h: 0.4 }, "la boîte est celle de la demande");
    for (voulu, obtenu) in [(10.0, 75), (900.0, 200), (102.0, 100), (77.0, 75), (f64::INFINITY, 200)] {
        e.app.set_chat_layer_full(full(true, Some(voulu))).unwrap();
        assert_eq!(e.app.get_chat_text_scale(), obtenu, "{voulu}");
    }
    // Pas un nombre : refusé sans rien changer.
    e.app.set_chat_layer_full(full(true, Some(125.0))).unwrap();
    assert_eq!(e.app.set_chat_layer_full(full(false, Some(f64::NAN))).unwrap_err().code, "tchat_invalide");
    assert_eq!(e.app.get_chat_text_scale(), 125);
    assert!(e.app.get_chat_layer().shown, "l'état précédent est gardé");
    // Redémarrage sur les mêmes fichiers.
    let again = env_in(e.dir.clone(), Opts::default());
    assert_eq!(again.app.get_chat_text_scale(), 125);
    assert_eq!(again.app.get_chat_layer_full().text_scale, Some(125.0));
}

#[tokio::test]
async fn sans_taille_demandee_la_taille_courante_est_gardee_et_set_chat_layer_ne_la_perd_pas() {
    let e = env(Opts::default());
    e.app.set_chat_layer_full(full(true, Some(175.0))).unwrap();
    e.app.set_chat_layer_full(full(false, None)).unwrap();
    assert_eq!(e.app.get_chat_text_scale(), 175);
    e.app.set_chat_layer(ChatLayerDto { shown: true, x: 0.0, y: 0.0, w: 0.5, h: 0.5 }).unwrap();
    assert_eq!(e.app.get_chat_text_scale(), 175);
    let v: Value = serde_json::from_str(&std::fs::read_to_string(e.dir.join("profils/p1/tchat.json")).unwrap()).unwrap();
    assert_eq!(v["textScale"], json!(175), "le fichier garde la taille");
}

#[tokio::test]
async fn un_tchat_json_ancien_sans_le_champ_se_lit_a_100_et_une_valeur_absurde_est_bornee() {
    let dir = temp_dir();
    std::fs::write(dir.join("tchat.json"), r#"{"shown":true,"x":0.1,"y":0.2,"w":0.3,"h":0.4}"#).unwrap();
    let e = env_in(dir, Opts::default());
    assert_eq!(e.app.get_chat_text_scale(), 100);
    assert!(e.app.get_chat_layer().shown, "le reste de l'état est lu");
    for (texte, attendu) in [("9999", 200), ("-5", 75), ("\"grand\"", 100), ("null", 100), ("133", 135)] {
        let dir = temp_dir();
        std::fs::write(dir.join("tchat.json"), format!(r#"{{"shown":true,"x":0.1,"y":0.2,"w":0.3,"h":0.4,"textScale":{texte}}}"#)).unwrap();
        assert_eq!(env_in(dir, Opts::default()).app.get_chat_text_scale(), attendu, "{texte}");
    }
}

#[tokio::test]
async fn la_touche_du_tchat_passe_par_les_commandes_de_raccourci_avec_l_identifiant_tchat() {
    let e = env(Opts::default());
    let png = png_header(256, 256);
    e.app.set_scene_icon("tchat", &b64(&png)).unwrap();
    assert_eq!(&std::fs::read(e.dir.join("raccourcis/.icones/tchat.ico")).unwrap()[22..], &png[..]);
    assert_eq!(e.app.set_scene_icon("tchat", &b64(b"pas un png")).unwrap_err().code, "icone");
    let path = e.app.scene_shortcut("tchat").unwrap();
    assert_eq!(path, e.dir.join("raccourcis/Tchat.url"));
    assert!(std::fs::read_to_string(&path).unwrap().contains("URL=streamlight://tchat"));
    // Les scènes continuent de marcher, et la synchronisation ne retire rien au tchat.
    assert!(e.app.scene_shortcut("jeu").unwrap().ends_with("Jeu.url"));
    e.app.save_scene(scene_dto("Course")).unwrap();
    assert!(path.is_file() && e.dir.join("raccourcis/.icones/tchat.ico").is_file());
}


// ---------------------------------------------------------------------------------------------
// Transition et thème Faisceau (rendus par shader)

#[tokio::test]
async fn la_transition_faisceau_est_livree_et_jouee_par_le_moteur_sans_fichier_video() {
    let e = env(Opts::default());
    with_transition(&e, "Jeu", Some("faisceau"));
    e.app.apply_scene("Démarrage").unwrap();
    e.app.apply_scene("Jeu").unwrap();
    // Le moteur reçoit l'identifiant de l'effet, pas un chemin de vidéo.
    assert_eq!(e.plays.lock().unwrap().as_slice(), [PathBuf::from("shader:faisceau")]);
    assert_eq!(on_air(&e).await.as_deref(), Some("Démarrage"));
    // Mêmes temps que les autres transitions : coupe à 570 ms.
    e.clock.advance(Duration::from_millis(569));
    e.app.tick_transitions();
    assert_eq!(on_air(&e).await.as_deref(), Some("Démarrage"));
    e.clock.advance(Duration::from_millis(1));
    e.app.tick_transitions();
    assert_eq!(on_air(&e).await.as_deref(), Some("Jeu"));
}

#[tokio::test]
async fn le_theme_faisceau_est_propose_avec_ses_trois_affiches() {
    let e = env(Opts::default());
    let themes = e.app.list_themes();
    let t = themes.iter().find(|t| t.id == "faisceau").expect("thème Faisceau livré");
    assert_eq!(t.name, "Faisceau");
    for clip in ["starting", "pause", "ending"] {
        assert!(t.posters.get(clip).is_some_and(|p| p.starts_with("data:image/jpeg;base64,")), "{clip}");
    }
}


// ---------------------------------------------------------------------------------------------
// Transition « Glissement » (intégrée au code : aucun volet, les éléments Écran et Webcam bougent)

use studio_core::slide::Frame;
use studio_engine::SlideEvent;

fn slide_events(e: &Env) -> Vec<SlideEvent> {
    std::mem::take(&mut *e.slide.lock().unwrap())
}

fn frames_in(events: &[SlideEvent]) -> Vec<Frame> {
    events.iter().filter_map(|ev| if let SlideEvent::Frames(f) = ev { Some(f.clone()) } else { None }).flatten().collect()
}

const CAM: Transform = Transform { x: 0.72, y: 0.70, w: 0.26, h: 0.26 };

#[tokio::test]
async fn la_webcam_entre_en_glissant_de_jeu_vers_jeu_webcam() {
    let e = env(Opts::default());
    with_transition(&e, "Jeu + Webcam", Some("glissement"));
    e.app.apply_scene("Jeu").unwrap();
    slide_events(&e);
    // Rien ne sort : la coupe est immédiate, sans volet vidéo ; les positions de départ précèdent la mise à l'antenne.
    e.app.apply_scene("Jeu + Webcam").unwrap();
    assert_eq!(on_air(&e).await.as_deref(), Some("Jeu + Webcam"));
    assert!(e.plays.lock().unwrap().is_empty(), "aucun volet");
    let ev = slide_events(&e);
    let prepare = ev.iter().position(|x| matches!(x, SlideEvent::Prepare(f) if !f.is_empty())).expect("départ préparé");
    let applied = ev.iter().position(|x| *x == SlideEvent::Applied("Jeu + Webcam".into())).expect("scène mise à l'antenne");
    assert!(prepare < applied, "départ réglé AVANT la mise à l'antenne : {ev:?}");
    if let SlideEvent::Prepare(start) = &ev[prepare] {
        assert_eq!(start[0], Frame { index: 0, rect: Transform::FULL });
        assert_eq!(start[1], Frame { index: 1, rect: Transform { x: 1.0, ..CAM } });
    }
    // Le tick de 20 ms fait avancer l'entrée de 350 ms ; la fin tombe exactement sur les positions enregistrées.
    e.clock.advance(Duration::from_millis(20));
    e.app.tick_transitions();
    let mid = frames_in(&slide_events(&e));
    assert!(mid.iter().any(|f| f.index == 1 && f.rect.x > CAM.x && f.rect.x < 1.0), "{mid:?}");
    e.clock.advance(Duration::from_millis(400));
    e.app.tick_transitions();
    let end = frames_in(&slide_events(&e));
    assert!(end.contains(&Frame { index: 1, rect: CAM }) && end.contains(&Frame { index: 0, rect: Transform::FULL }), "{end:?}");
    e.clock.advance(Duration::from_millis(100));
    e.app.tick_transitions();
    assert!(slide_events(&e).is_empty(), "plus rien à envoyer une fois fini");
}

#[tokio::test]
async fn la_webcam_sort_en_glissant_puis_la_scene_change_a_la_coupe() {
    let e = env(Opts::default());
    with_transition(&e, "Jeu", Some("glissement"));
    e.app.apply_scene("Jeu + Webcam").unwrap();
    slide_events(&e);
    e.app.apply_scene("Jeu").unwrap();
    assert_eq!(on_air(&e).await.as_deref(), Some("Jeu + Webcam"), "la scène change à la coupe, pas avant");
    e.clock.advance(Duration::from_millis(125));
    e.app.tick_transitions();
    let out = frames_in(&slide_events(&e));
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].index, 1);
    assert!(out[0].rect.x > CAM.x && out[0].rect.x < 1.0);
    e.clock.advance(Duration::from_millis(125));
    e.app.tick_transitions();
    assert_eq!(on_air(&e).await.as_deref(), Some("Jeu"));
    let ev = slide_events(&e);
    assert!(ev.contains(&SlideEvent::Applied("Jeu".into())));
    e.clock.advance(Duration::from_millis(400));
    e.app.tick_transitions();
    let end = frames_in(&slide_events(&e));
    assert_eq!(end, vec![Frame { index: 0, rect: Transform::FULL }]);
}

#[tokio::test]
async fn une_demande_pendant_le_glissement_repart_de_la_position_affichee() {
    let e = env(Opts::default());
    with_transition(&e, "Jeu", Some("glissement"));
    with_transition(&e, "Jeu + Webcam", Some("glissement"));
    e.app.apply_scene("Jeu + Webcam").unwrap();
    e.app.apply_scene("Jeu").unwrap();
    e.clock.advance(Duration::from_millis(150));
    e.app.tick_transitions();
    let shown = frames_in(&slide_events(&e)).pop().unwrap().rect;
    // On revient à Jeu + Webcam avant la coupe : la webcam repart de là où elle est, sans saut.
    e.app.apply_scene("Jeu + Webcam").unwrap();
    assert_eq!(on_air(&e).await.as_deref(), Some("Jeu + Webcam"));
    let ev = slide_events(&e);
    let start = ev.iter().find_map(|x| if let SlideEvent::Prepare(f) = x { Some(f.clone()) } else { None }).unwrap();
    assert!((start[1].rect.x - shown.x).abs() < 1e-6, "{:?} vs {shown:?}", start[1]);
    e.clock.advance(Duration::from_millis(400));
    e.app.tick_transitions();
    assert!(frames_in(&slide_events(&e)).contains(&Frame { index: 1, rect: CAM }));
}

#[tokio::test]
async fn une_autre_transition_pendant_un_glissement_remet_les_elements_en_place() {
    let e = env(Opts::default());
    with_transition(&e, "Jeu", Some("glissement"));
    with_transition(&e, "Pause", Some("tuiles"));
    e.app.apply_scene("Jeu + Webcam").unwrap();
    e.app.apply_scene("Jeu").unwrap();
    e.clock.advance(Duration::from_millis(100));
    e.app.tick_transitions();
    slide_events(&e);
    e.app.apply_scene("Pause").unwrap();
    let ev = slide_events(&e);
    assert!(frames_in(&ev).contains(&Frame { index: 1, rect: CAM }), "la webcam retrouve sa place enregistrée : {ev:?}");
    assert!(e.plays.lock().unwrap()[0].ends_with("tuiles/transition.webm"));
    // Le glissement abandonné ne coupe pas vers Jeu.
    e.clock.advance(Duration::from_millis(300));
    e.app.tick_transitions();
    assert_ne!(on_air(&e).await.as_deref(), Some("Jeu"));
}

#[tokio::test]
async fn la_premiere_scene_et_la_meme_scene_ne_glissent_pas() {
    let e = env(Opts::default());
    with_transition(&e, "Jeu", Some("glissement"));
    e.app.apply_scene("Jeu").unwrap();
    assert!(!slide_events(&e).iter().any(|x| matches!(x, SlideEvent::Prepare(_) | SlideEvent::Frames(_))));
    e.app.apply_scene("Jeu").unwrap();
    assert!(!slide_events(&e).iter().any(|x| matches!(x, SlideEvent::Prepare(_) | SlideEvent::Frames(_))));
}

#[tokio::test]
async fn un_echec_de_la_coupe_abandonne_le_glissement_sans_changer_de_scene() {
    let e = env(Opts { webcam: false, ..Opts::default() });
    with_transition(&e, "Jeu + Webcam", Some("glissement"));
    e.app.apply_scene("Jeu").unwrap();
    assert!(e.app.apply_scene("Jeu + Webcam").is_err());
    assert_eq!(on_air(&e).await.as_deref(), Some("Jeu"));
    e.clock.advance(Duration::from_millis(1000));
    e.app.tick_transitions();
    assert_eq!(on_air(&e).await.as_deref(), Some("Jeu"));
}

#[test]
fn calque_avatar_fait_l_aller_retour_et_reste_unique() {
    let d = dto_with(ItemKindDto::Avatar, [0.6, 0.4, 0.4, 0.6]);
    let scene = d.clone().into_scene().unwrap();
    assert_eq!(scene.items[0].kind, ItemKind::Avatar);
    assert!(!scene.items[0].mirror);
    let json = serde_json::to_value(SceneDto::from(&scene)).unwrap();
    assert_eq!(json["items"][0]["kind"], json!({ "type": "Avatar" }));
    let relu: SceneDto = serde_json::from_value(json).unwrap();
    assert_eq!(relu.into_scene().unwrap(), scene);
    let mut deux = d;
    deux.items.push(deux.items[0].clone());
    assert!(deux.into_scene().unwrap_err().to_string().contains("un seul avatar"));
}
