//! Source native libobs « streamlight_faisceau » : dessine les écrans du thème Faisceau et le volet de la transition
//! Faisceau avec un effet (shader) exécuté par libobs sur le GPU. DEUXIÈME ET DERNIER MODULE `unsafe` DU MOTEUR,
//! avec `preview_gpu.rs` (exception approuvée par l'utilisateur, voir orchestrator/DECISIONS.md et le contrôle C21).
//!
//! Tout le code non vérifié par le compilateur est ici et suit `obs_source_info` d'OBS Studio 32.1 (libobs/obs-source.h,
//! déclaration relue dans `bindings_win.rs` de la crate libobs 6.0.1) et la façon dont les sources de couleur et les
//! filtres d'obs-filters créent et utilisent leurs effets : `obs_register_source_s`, `gs_effect_create`,
//! `gs_effect_get_param_by_name`, `gs_effect_set_float`, `gs_effect_loop`, `gs_draw_sprite(NULL, 0, w, h)`.
//!
//! Contrat de sûreté :
//! - les rappels `extern "C"` ne laissent jamais passer une panique (`catch_unwind`) ;
//! - le pointeur de données d'une source est une `Box<SourceData>` créée par `create` et libérée par `destroy` (libobs
//!   ne les appelle qu'une fois chacune) ; `update` et le rendu n'en lisent que des atomiques ;
//! - l'effet est créé dans `video_render`, donc dans le contexte graphique de libobs (le seul où `gs_effect_create`
//!   est permis), et jamais détruit (il vit autant que la session graphique, libobs libère le tout à l'arrêt) ;
//! - un effet qui ne compile pas (ou dont un paramètre manque) donne une couleur unie pour les fonds, rien pour le
//!   volet, et UNE ligne de journal : jamais de plantage ni de direct interrompu ;
//! - la compilation est encadrée par un fichier témoin (voir `shader_state::witness_open`) : si la précédente a été
//!   interrompue, l'effet n'est pas recompilé pendant la session.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, Once};
use std::time::{Instant, SystemTime};

use crate::diag;
use crate::shader_state::{effect_text, global, witness_close, witness_dir, witness_open, CompileGate};

/// Identifiant libobs de la source (celui de `ObsEngine::add_shader_source`).
pub const SOURCE_ID: &str = "streamlight_faisceau";
/// Clés des réglages de la source.
pub const KEY_MODE: &str = "mode";
pub const KEY_WIDTH: &str = "width";
pub const KEY_HEIGHT: &str = "height";
pub const KEY_EFFECT: &str = "effect";
pub const KEY_CHAIN: &str = "chain";

/// Fond de repli : #0d0e12, au format de `gs_effect_set_color` (0xAABBGGRR).
const FALLBACK_COLOR: u32 = 0xFF12_0E0D;

/// Réglages d'une source, lus à chaque image sans verrou long.
struct SourceData {
    /// 0 démarrage, 1 pause, 2 fin, 3 volet de transition Faisceau, 4 Rubans, 5 Vent de sable, 6 Éclat de soleil (transitions de scène).
    mode: AtomicU32,
    /// Enchaînement entre compositions : 0 Rubans, 1 Vent de sable, 2 Éclat de soleil.
    chain: AtomicU32,
    width: AtomicU32,
    height: AtomicU32,
    effect: Mutex<String>,
}

/// Effet compilé et ses paramètres.
struct Gfx {
    effect: *mut libobs::gs_effect_t,
    res_x: *mut libobs::gs_eparam_t,
    res_y: *mut libobs::gs_eparam_t,
    mode: *mut libobs::gs_eparam_t,
    phase: *mut libobs::gs_eparam_t,
    tighten: *mut libobs::gs_eparam_t,
    sweep: *mut libobs::gs_eparam_t,
    progress: *mut libobs::gs_eparam_t,
    chain: *mut libobs::gs_eparam_t,
}

thread_local! {
    /// Effets du fil graphique de libobs (le rendu s'exécute toujours sur ce fil) : `None` = échec déjà journalisé.
    static EFFECTS: RefCell<HashMap<String, Option<Gfx>>> = RefCell::new(HashMap::new());
}

/// Enregistre la source auprès de libobs. À appeler une fois libobs démarré, avant de créer une source de ce type ;
/// sans effet si déjà fait.
pub fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: `obs_source_info` est une structure C de pointeurs de fonctions facultatifs et d'entiers : tout à zéro
        // est une valeur valide (pas de rappel, pointeurs nuls, type d'entrée, icône inconnue).
        let mut info: libobs::obs_source_info = unsafe { std::mem::zeroed() };
        info.id = c"streamlight_faisceau".as_ptr();
        info.type_ = libobs::obs_source_type_OBS_SOURCE_TYPE_INPUT as _;
        info.output_flags = libobs::OBS_SOURCE_VIDEO | libobs::OBS_SOURCE_CUSTOM_DRAW;
        info.get_name = Some(cb_get_name);
        info.create = Some(cb_create);
        info.destroy = Some(cb_destroy);
        info.get_width = Some(cb_width);
        info.get_height = Some(cb_height);
        info.get_defaults = Some(cb_defaults);
        info.update = Some(cb_update);
        info.video_render = Some(cb_render);
        // SAFETY: `info` est entièrement initialisée et vivante pendant l'appel ; libobs en copie le contenu
        // (`obs_register_source_s` mémorise `size` octets) ; `id` est une chaîne statique.
        unsafe { libobs::obs_register_source_s(&info, std::mem::size_of::<libobs::obs_source_info>()) };
        diag::info(&format!("source native « {SOURCE_ID} » enregistrée"));
    });
}

unsafe extern "C" fn cb_get_name(_type_data: *mut c_void) -> *const c_char {
    c"StreamLight Faisceau".as_ptr()
}

/// Lit les réglages d'une source depuis un `obs_data_t` dans `data`.
///
/// # Safety
/// `settings` est un `obs_data_t` valide fourni par libobs pendant `create` ou `update`.
unsafe fn read_settings(data: &SourceData, settings: *mut libobs::obs_data_t) {
    let get_int = |key: &CStr| libobs::obs_data_get_int(settings, key.as_ptr());
    let mode = get_int(c"mode").clamp(0, 6) as u32;
    data.chain.store(get_int(c"chain").clamp(0, 2) as u32, Ordering::Relaxed);
    let width = get_int(c"width").clamp(16, 16_384) as u32;
    let height = get_int(c"height").clamp(16, 16_384) as u32;
    data.mode.store(mode, Ordering::Relaxed);
    data.width.store(width, Ordering::Relaxed);
    data.height.store(height, Ordering::Relaxed);
    let effect = libobs::obs_data_get_string(settings, c"effect".as_ptr());
    if !effect.is_null() {
        if let Ok(s) = CStr::from_ptr(effect).to_str() {
            if let Ok(mut g) = data.effect.lock() {
                if *g != s {
                    *g = s.to_string();
                }
            }
        }
    }
}

unsafe extern "C" fn cb_create(settings: *mut libobs::obs_data_t, _source: *mut libobs::obs_source_t) -> *mut c_void {
    catch_unwind(AssertUnwindSafe(|| {
        let data = Box::new(SourceData {
            mode: AtomicU32::new(0),
            chain: AtomicU32::new(0),
            width: AtomicU32::new(1920),
            height: AtomicU32::new(1080),
            effect: Mutex::new(String::from("faisceau")),
        });
        // SAFETY: `settings` vient de libobs, valide pendant `create`.
        unsafe { read_settings(&data, settings) };
        Box::into_raw(data) as *mut c_void
    }))
    .unwrap_or(std::ptr::null_mut())
}

unsafe extern "C" fn cb_destroy(data: *mut c_void) {
    if data.is_null() {
        return;
    }
    // SAFETY: `data` vient de `Box::into_raw` dans `cb_create` ; libobs ne détruit une source qu'une fois, après le
    // dernier rendu.
    let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(data as *mut SourceData) })));
}

unsafe extern "C" fn cb_update(data: *mut c_void, settings: *mut libobs::obs_data_t) {
    if data.is_null() {
        return;
    }
    // SAFETY: pointeurs fournis par libobs, valides pendant l'appel ; `SourceData` n'est lue que par atomiques.
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe { read_settings(&*(data as *const SourceData), settings) }));
}

unsafe extern "C" fn cb_width(data: *mut c_void) -> u32 {
    if data.is_null() {
        return 0;
    }
    // SAFETY: `data` est une `SourceData` vivante (voir `cb_destroy`).
    unsafe { (*(data as *const SourceData)).width.load(Ordering::Relaxed) }
}

unsafe extern "C" fn cb_height(data: *mut c_void) -> u32 {
    if data.is_null() {
        return 0;
    }
    // SAFETY: idem `cb_width`.
    unsafe { (*(data as *const SourceData)).height.load(Ordering::Relaxed) }
}

unsafe extern "C" fn cb_defaults(settings: *mut libobs::obs_data_t) {
    // SAFETY: `settings` fourni par libobs, valide pendant l'appel.
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
        libobs::obs_data_set_default_int(settings, c"mode".as_ptr(), 0);
        libobs::obs_data_set_default_int(settings, c"chain".as_ptr(), 0);
        libobs::obs_data_set_default_int(settings, c"width".as_ptr(), 1920);
        libobs::obs_data_set_default_int(settings, c"height".as_ptr(), 1080);
        libobs::obs_data_set_default_string(settings, c"effect".as_ptr(), c"faisceau".as_ptr());
    }));
}

unsafe extern "C" fn cb_render(data: *mut c_void, _effect: *mut libobs::gs_effect_t) {
    if data.is_null() {
        return;
    }
    // SAFETY: `data` est une `SourceData` vivante ; le rappel s'exécute sur le fil graphique, contexte actif.
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe { render(&*(data as *const SourceData)) }));
}

/// Dessine une image.
///
/// # Safety
/// À appeler seulement depuis `video_render` (contexte graphique de libobs actif sur ce fil).
unsafe fn render(data: &SourceData) {
    let mode = data.mode.load(Ordering::Relaxed);
    let (w, h) = (data.width.load(Ordering::Relaxed), data.height.load(Ordering::Relaxed));
    let effect_id = match data.effect.try_lock() {
        Ok(g) => g.clone(),
        Err(_) => return,
    };
    let frame = global().frame(Instant::now(), SystemTime::now());
    let drawn = EFFECTS.with(|cell| {
        let mut map = cell.borrow_mut();
        if !map.contains_key(&effect_id) {
            // Texte pas encore enregistré par le moteur (ou verrou pris) : repli sans rien mémoriser, réessai à l'image suivante.
            let Some(text) = effect_text(&effect_id) else { return false };
            let gfx = match text {
                Ok(t) => create_effect(&effect_id, &t),
                Err(why) => {
                    diag::warn(&format!("shader « {effect_id} » : {why} ; repli sur une couleur unie"));
                    None
                }
            };
            map.insert(effect_id.clone(), gfx);
        }
        let Some(Some(gfx)) = map.get(&effect_id) else { return false };
        // Modes 3 à 6 : volets de transition (transparents hors transition) ; 0 à 2 : fonds.
        let progress = if mode >= 3 { frame.progress } else { -1.0 };
        if mode >= 3 && progress < 0.0 {
            // Hors transition : rien n'est dessiné (le volet est transparent).
            return true;
        }
        gs_set(gfx.res_x, w as f32);
        gs_set(gfx.res_y, h as f32);
        gs_set(gfx.mode, mode as f32);
        gs_set(gfx.phase, frame.phase);
        gs_set(gfx.tighten, frame.tighten);
        gs_set(gfx.sweep, frame.sweep);
        gs_set(gfx.progress, progress);
        gs_set(gfx.chain, data.chain.load(Ordering::Relaxed) as f32);
        // SAFETY: effet valide créé sur ce fil graphique ; le nom de la technique est celui de l'effet.
        while unsafe { libobs::gs_effect_loop(gfx.effect, c"Draw".as_ptr()) } {
            // SAFETY: dessin plein cadre d'un quadrilatère sans texture, comme la source de couleur d'OBS.
            unsafe { libobs::gs_draw_sprite(std::ptr::null_mut(), 0, w, h) };
        }
        true
    });
    if !drawn && mode < 3 {
        draw_solid(w, h);
    }
}

/// Règle un paramètre flottant.
fn gs_set(param: *mut libobs::gs_eparam_t, value: f32) {
    // SAFETY: `param` vient de `gs_effect_get_param_by_name` sur un effet vivant, vérifié non nul à la création.
    unsafe { libobs::gs_effect_set_float(param, value) };
}

/// Fond uni de repli : effet « solid » de libobs, couleur #0d0e12.
fn draw_solid(w: u32, h: u32) {
    // SAFETY: effet de base de libobs, valide pendant toute la session graphique ; appelé depuis le fil graphique.
    unsafe {
        let solid = libobs::obs_get_base_effect(libobs::obs_base_effect_OBS_EFFECT_SOLID as _);
        if solid.is_null() {
            return;
        }
        let color = libobs::gs_effect_get_param_by_name(solid, c"color".as_ptr());
        if color.is_null() {
            return;
        }
        libobs::gs_effect_set_color(color, FALLBACK_COLOR);
        while libobs::gs_effect_loop(solid, c"Solid".as_ptr()) {
            libobs::gs_draw_sprite(std::ptr::null_mut(), 0, w, h);
        }
    }
}

/// Compile l'effet et retrouve ses paramètres ; `None` (et une ligne de journal) au moindre échec.
fn create_effect(id: &str, text: &str) -> Option<Gfx> {
    let Ok(source) = CString::new(text) else {
        diag::warn(&format!("shader « {id} » : le texte de l'effet contient un octet nul ; repli sur une couleur unie"));
        return None;
    };
    let name = CString::new(format!("{id}.effect")).ok()?;
    // Filet de sécurité : un témoin est écrit avant la compilation et effacé après. Retrouvé au démarrage suivant, il
    // signale une compilation interrompue (plantage de D3DCompile, fermeture forcée) : pas de nouvelle tentative
    // pendant cette session, couleur unie, témoin effacé pour réessayer au prochain démarrage.
    let dir = witness_dir();
    if let Some(d) = &dir {
        if witness_open(d, id) == CompileGate::Interrupted {
            diag::warn(&format!(
                "shader « {id} » : la compilation précédente de l'effet n'a pas fini (plantage ou fermeture forcée) ; \
                 l'effet n'est pas recompilé pendant cette session (couleur unie), nouvel essai au prochain démarrage"
            ));
            return None;
        }
    }
    diag::info(&format!("shader « {id} » : compilation de l'effet commencée"));
    let started = Instant::now();
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: appelé depuis `video_render` (contexte graphique actif) ; les chaînes sont des CString vivantes ;
    // `error` reçoit une chaîne allouée par libobs, libérée avec `bfree` ci-dessous.
    let effect = unsafe { libobs::gs_effect_create(source.as_ptr(), name.as_ptr(), &mut error) };
    // Revenu de la compilation (réussie ou refusée proprement) : le témoin n'a plus lieu d'être.
    if let Some(d) = &dir {
        witness_close(d, id);
    }
    let elapsed_ms = started.elapsed().as_millis();
    if effect.is_null() {
        // SAFETY: `error` est nul ou une chaîne C valide allouée par libobs.
        let why = unsafe {
            if error.is_null() {
                "erreur inconnue".to_string()
            } else {
                let s = CStr::from_ptr(error).to_string_lossy().into_owned();
                libobs::bfree(error as *mut c_void);
                s
            }
        };
        diag::warn(&format!("shader « {id} » : l'effet ne compile pas ({elapsed_ms} ms) : {}", why.trim()));
        return None;
    }
    let param = |n: &CStr| {
        // SAFETY: `effect` vient d'être créé et n'est pas nul.
        unsafe { libobs::gs_effect_get_param_by_name(effect, n.as_ptr()) }
    };
    let gfx = Gfx {
        effect,
        res_x: param(c"res_x"),
        res_y: param(c"res_y"),
        mode: param(c"mode"),
        phase: param(c"phase"),
        tighten: param(c"tighten"),
        sweep: param(c"sweep"),
        progress: param(c"progress"),
        chain: param(c"chain"),
    };
    let all = [gfx.res_x, gfx.res_y, gfx.mode, gfx.phase, gfx.tighten, gfx.sweep, gfx.progress, gfx.chain];
    if all.iter().any(|p| p.is_null()) {
        diag::warn(&format!("shader « {id} » : un paramètre de l'effet manque ; repli sur une couleur unie"));
        // SAFETY: l'effet vient d'être créé sur ce fil graphique et n'est référencé nulle part ailleurs.
        unsafe { libobs::gs_effect_destroy(effect) };
        return None;
    }
    diag::info(&format!("shader « {id} » : effet compilé en {elapsed_ms} ms"));
    Some(gfx)
}
