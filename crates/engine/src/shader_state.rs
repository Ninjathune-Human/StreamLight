//! État partagé entre le moteur (qui l'écrit) et le rendu du shader (qui le lit à chaque image, depuis le fil
//! graphique de libobs). Uniquement des atomiques : le rendu ne prend jamais de verrou et ne bloque jamais.
//! Ce module est sûr (aucun code non vérifié) et se teste sous Linux ; la source libobs qui le lit est dans
//! `shader_source` (Windows seulement).

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use studio_core::shader::{countdown_inputs, transition_progress, ShaderInputs};

/// Période de la phase d'animation : multiple de la boucle de 30 s de chaque écran du thème Faisceau.
pub const LOOP_SECONDS: f64 = 240.0;
/// Valeur « absent » des atomiques.
const NONE: u64 = u64::MAX;

/// Valeurs d'une image, telles que l'effet les reçoit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Secondes d'animation, dans `[0, LOOP_SECONDS)`.
    pub phase: f32,
    pub tighten: f32,
    /// -1 hors balayage.
    pub sweep: f32,
    /// Avancement de la transition de 0 à 1 ; -1 hors transition.
    pub progress: f32,
}

#[derive(Debug)]
pub struct ShaderState {
    base: Instant,
    /// Durée du compte à rebours en millisecondes, `NONE` sans compte à rebours dans la scène.
    countdown_ms: AtomicU64,
    /// Départ du compte à rebours, en millisecondes depuis l'époque Unix ; `NONE` s'il n'est pas démarré.
    started_ms: AtomicU64,
    /// Départ de la transition, en nanosecondes depuis `base` ; `NONE` sans transition.
    transition_ns: AtomicU64,
    transition_ms: AtomicU32,
}

impl Default for ShaderState {
    fn default() -> Self {
        Self::new()
    }
}

impl ShaderState {
    pub fn new() -> Self {
        Self {
            base: Instant::now(),
            countdown_ms: AtomicU64::new(NONE),
            started_ms: AtomicU64::new(NONE),
            transition_ns: AtomicU64::new(NONE),
            transition_ms: AtomicU32::new(0),
        }
    }

    /// Origine des temps de ce moteur.
    pub fn base(&self) -> Instant {
        self.base
    }

    /// Compte à rebours du premier élément visible de la scène à l'antenne : sa durée et son départ.
    pub fn set_countdown(&self, duration: Option<Duration>, started: Option<SystemTime>) {
        let ms = |d: Duration| u64::try_from(d.as_millis()).unwrap_or(NONE - 1);
        self.countdown_ms.store(duration.map_or(NONE, ms), Ordering::Relaxed);
        let start = started.and_then(|s| s.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(NONE, ms);
        self.started_ms.store(start, Ordering::Relaxed);
    }

    /// Lance la transition à l'instant `now`.
    pub fn start_transition(&self, now: Instant, duration_ms: u32) {
        let ns = u64::try_from(now.saturating_duration_since(self.base).as_nanos()).unwrap_or(NONE - 1);
        self.transition_ms.store(duration_ms, Ordering::Relaxed);
        self.transition_ns.store(ns, Ordering::Relaxed);
    }

    /// Valeurs de l'image à l'instant `now` (horloge murale `wall` pour le compte à rebours).
    pub fn frame(&self, now: Instant, wall: SystemTime) -> Frame {
        let mut inputs = ShaderInputs::NEUTRAL;
        let countdown = self.countdown_ms.load(Ordering::Relaxed);
        let started = self.started_ms.load(Ordering::Relaxed);
        if countdown != NONE {
            let started = (started != NONE).then(|| SystemTime::UNIX_EPOCH + Duration::from_millis(started));
            inputs = countdown_inputs(Duration::from_millis(countdown), started, wall);
        }
        // `phase_offset` et `tighten` ne sont plus dessinés : le cycle garde sa vitesse et le compte à rebours ne joue que
        // sur `sweep` (au zéro, le faisceau Rubans traverse l'écran une fois, sans rien effacer).
        let t = now.saturating_duration_since(self.base).as_secs_f64();
        let progress = match self.transition_ns.load(Ordering::Relaxed) {
            NONE => -1.0,
            ns => {
                let since = now.saturating_duration_since(self.base).saturating_sub(Duration::from_nanos(ns));
                transition_progress(since, self.transition_ms.load(Ordering::Relaxed)).unwrap_or(-1.0)
            }
        };
        Frame { phase: t.rem_euclid(LOOP_SECONDS) as f32, tighten: inputs.tighten, sweep: inputs.sweep, progress }
    }
}

// ---------------------------------------------------------------------------------------------
// Témoin de compilation : un effet trop lourd peut faire planter ou bloquer D3DCompile (le fil graphique de libobs ne
// répond plus et l'application se ferme ou est fermée de force). Avant de compiler, le moteur écrit un fichier témoin
// et l'efface après ; s'il le retrouve au démarrage suivant, la compilation précédente n'a pas fini : l'effet n'est
// pas recompilé pendant cette session (couleur unie), le témoin est effacé et la session d'après réessaie.

/// Dossier du témoin : `%APPDATA%\obs-leger` (le dossier de configuration de StreamLight). `None` sans `APPDATA`.
pub fn witness_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("obs-leger"))
}

/// Chemin du témoin d'un effet dans `dir`.
pub fn witness_file(dir: &std::path::Path, id: &str) -> std::path::PathBuf {
    dir.join(format!("compilation-{id}.encours"))
}

/// Verdict avant compilation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompileGate {
    /// Aucun témoin : compiler (le témoin est maintenant écrit, à effacer avec `witness_close`).
    Go,
    /// Témoin présent : la compilation précédente a été interrompue. Ne pas compiler ; le témoin vient d'être effacé.
    Interrupted,
}

/// Ouvre le témoin. Si le témoin ne peut pas être écrit, la compilation est tentée quand même (sans protection).
pub fn witness_open(dir: &std::path::Path, id: &str) -> CompileGate {
    let file = witness_file(dir, id);
    if file.exists() {
        let _ = std::fs::remove_file(&file);
        return CompileGate::Interrupted;
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&file, b"compilation de l'effet en cours\n");
    CompileGate::Go
}

/// Efface le témoin : la compilation s'est terminée (réussie ou refusée proprement par le compilateur).
pub fn witness_close(dir: &std::path::Path, id: &str) {
    let _ = std::fs::remove_file(witness_file(dir, id));
}

// ---------------------------------------------------------------------------------------------
// Texte des effets : assemblé et lu par le moteur (fil du moteur), consulté par le rendu sans jamais attendre.

/// Ligne de `faisceau.effect` remplacée par le corps de dessin partagé (`corps.hlsli`).
pub const CORPS_MARKER: &str = "//@CORPS";

/// Insère `body` à la place du marqueur (exactement un) de `effect`.
pub fn assemble_effect(effect: &str, body: &str) -> Result<String, String> {
    if effect.matches(CORPS_MARKER).count() != 1 {
        return Err(format!("l'effet doit contenir exactement un marqueur {CORPS_MARKER}"));
    }
    if body.trim().is_empty() {
        return Err("corps de dessin vide".to_string());
    }
    Ok(effect.replacen(CORPS_MARKER, body, 1))
}

/// Lit `<dossier>/<id>/faisceau.effect` et `corps.hlsli` dans le premier dossier qui contient l'effet, et les assemble.
pub fn load_effect_text(dirs: &[std::path::PathBuf], id: &str) -> Result<String, String> {
    if !crate::shader_state::valid_effect_id(id) {
        return Err(format!("identifiant d'effet « {id} » invalide"));
    }
    for root in dirs {
        let dir = root.join(id);
        let effect_path = dir.join("faisceau.effect");
        if !effect_path.is_file() {
            continue;
        }
        let effect = std::fs::read_to_string(&effect_path).map_err(|e| format!("{} illisible : {e}", effect_path.display()))?;
        let body_path = dir.join("corps.hlsli");
        let body = std::fs::read_to_string(&body_path).map_err(|e| format!("{} illisible : {e}", body_path.display()))?;
        return assemble_effect(&effect, &body);
    }
    Err(format!("effet « {id} » introuvable dans les dossiers de shaders"))
}

/// Identifiant d'effet valable : minuscules, chiffres et tirets (même règle que les thèmes).
pub fn valid_effect_id(id: &str) -> bool {
    studio_core::theme::is_valid_id(id)
}

type EffectTexts = std::sync::Mutex<std::collections::HashMap<String, Result<String, String>>>;

fn texts() -> &'static EffectTexts {
    static TEXTS: std::sync::OnceLock<EffectTexts> = std::sync::OnceLock::new();
    TEXTS.get_or_init(Default::default)
}

/// Le moteur enregistre le texte (ou l'échec de lecture) d'un effet avant de créer une source qui l'utilise.
pub fn register_effect_text(id: &str, text: Result<String, String>) {
    texts().lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), text);
}

/// Texte enregistré d'un effet ; `None` s'il n'est pas encore enregistré ou si le verrou est pris à cet instant
/// (le rendu réessaie à l'image suivante, il n'attend jamais).
pub fn effect_text(id: &str) -> Option<Result<String, String>> {
    texts().try_lock().ok()?.get(id).cloned()
}

/// État partagé du processus : le rendu des sources et le moteur le lisent et l'écrivent.
pub fn global() -> &'static ShaderState {
    static STATE: std::sync::OnceLock<ShaderState> = std::sync::OnceLock::new();
    STATE.get_or_init(ShaderState::new)
}
