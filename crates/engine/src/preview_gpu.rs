//! Lecture d'une image d'une source libobs pour l'aperçu. SEUL MODULE `unsafe` DU MOTEUR.
//!
//! STATUT : écrit d'après les déclarations du crate `libobs` 6.0.1 (bindings Windows) et la
//! méthode du code de capture d'écran d'OBS Studio (texrender, surface de transfert, source
//! déclarée « visible » le temps du rendu). L'écran s'affiche sous Windows (run 0aba814) ; la
//! webcam n'apparaissait pas, d'où les surfaces propres à chaque source et le journal détaillé.
//!
//! Principe, pensé pour ne jamais gêner le direct :
//! - une source par appel ; chaque source a ses propres objets graphiques (une alternance entre
//!   deux sources de tailles différentes ne perd donc plus d'image) ;
//! - pendant un direct, deux temps : l'appel N rend la source et lance la copie vers une surface de
//!   transfert, l'appel N+1 lit cette surface (copie terminée : aucune attente du GPU) ; hors
//!   direct, un seul temps (rendre, copier, lire), l'attente éventuelle ne gêne personne ;
//! - tout passe par l'acteur libobs du wrapper (`run_with_obs_result`), jamais depuis un autre fil ;
//! - le contexte graphique (`obs_enter_graphics`) est rendu par un garde, même en cas de panique ;
//! - aucune panique ne sort : `catch_unwind` autour du travail ;
//! - les objets graphiques ne sont détruits qu'en changeant de taille : à la fermeture ils sont
//!   laissés, car les détruire après l'arrêt de libobs serait pire.

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use libobs_wrapper::runtime::ObsRuntime;
use libobs_wrapper::sys as c;
use libobs_wrapper::unsafe_send::SmartPointerSendable;

/// Poignée de fenêtre pour l'affichage natif du programme (fenêtre d'aperçu).
///
/// Les créations de poignée sont le seul `unsafe` du wrapper côté affichage : le contrat est que le
/// HWND reste vivant tant que l'affichage existe. L'appelant (`ObsEngine`) retire l'affichage AVANT
/// que la fenêtre soit détruite (`native_preview_detach`).
pub(crate) fn window_handle(hwnd: isize) -> libobs_wrapper::display::ObsWindowHandle {
    // SAFETY: voir ci-dessus ; la fenêtre Tauri est vivante jusqu'à la fin de `detach`.
    unsafe { libobs_wrapper::display::ObsWindowHandle::new_from_handle(hwnd as *mut std::ffi::c_void) }
}

/// Image lue : BGRA, sans marge de ligne, pour l'élément `item`.
pub(crate) struct RawFrame {
    pub item: usize,
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Résultat d'un appel : l'image éventuelle, la taille de la source, et la raison de l'absence
/// d'image (pour le journal et le message de l'interface).
pub(crate) struct CaptureResult {
    pub frame: Option<RawFrame>,
    pub source_size: (u32, u32),
    pub note: Option<String>,
}

/// Pointeur brut déplacé vers l'acteur libobs. Valide parce que l'appelant attend la fin du travail
/// (appel bloquant) avant de rendre la main.
struct SendPtr<T>(T);
// SAFETY: voir ci-dessus ; le pointeur n'est utilisé que pendant l'appel bloquant.
unsafe impl<T> Send for SendPtr<T> {}

/// Garde du contexte graphique de libobs : rendu à coup sûr, même en cas de panique.
struct GraphicsGuard;

impl GraphicsGuard {
    /// # Safety
    /// À appeler sur l'acteur libobs, libobs démarré.
    unsafe fn enter() -> Self {
        c::obs_enter_graphics();
        GraphicsGuard
    }
}

impl Drop for GraphicsGuard {
    fn drop(&mut self) {
        // SAFETY: le garde n'existe qu'après `enter`.
        unsafe { c::obs_leave_graphics() };
    }
}

/// Objets graphiques d'une source.
struct Surfaces {
    texrender: *mut c::gs_texrender_t,
    stage: *mut c::gs_stagesurf_t,
    width: u32,
    height: u32,
    /// Une copie attend dans la surface de transfert.
    staged: bool,
}

impl Surfaces {
    fn empty() -> Self {
        Self { texrender: ptr::null_mut(), stage: ptr::null_mut(), width: 0, height: 0, staged: false }
    }

    /// # Safety
    /// Sous le contexte graphique.
    unsafe fn destroy(&mut self) {
        if !self.texrender.is_null() {
            c::gs_texrender_destroy(self.texrender);
            self.texrender = ptr::null_mut();
        }
        if !self.stage.is_null() {
            c::gs_stagesurface_destroy(self.stage);
            self.stage = ptr::null_mut();
        }
        self.width = 0;
        self.height = 0;
        self.staged = false;
    }

    /// Lit la surface de transfert (la copie doit être lancée). `None` si la lecture est refusée.
    ///
    /// # Safety
    /// Sous le contexte graphique ; `stage` valide.
    unsafe fn read(&mut self, item: usize) -> Option<RawFrame> {
        self.staged = false;
        let mut data: *mut u8 = ptr::null_mut();
        let mut linesize: u32 = 0;
        if !c::gs_stagesurface_map(self.stage, &mut data, &mut linesize) {
            return None;
        }
        let mut frame = None;
        if !data.is_null() {
            let row = self.width as usize * 4;
            let mut bgra = Vec::with_capacity(row * self.height as usize);
            for y in 0..self.height as usize {
                let line = std::slice::from_raw_parts(data.add(y * linesize as usize), row);
                bgra.extend_from_slice(line);
            }
            frame = Some(RawFrame { item, width: self.width, height: self.height, bgra });
        }
        c::gs_stagesurface_unmap(self.stage);
        frame
    }
}

pub(crate) struct PreviewGpu {
    surfaces: HashMap<usize, Surfaces>,
}

// SAFETY: les pointeurs ne sont utilisés que dans `step`, sur l'acteur libobs, sous le contexte
// graphique, et `PreviewGpu` n'est touché que par `&mut self` (un seul appel à la fois).
unsafe impl Send for PreviewGpu {}

impl PreviewGpu {
    pub(crate) fn new() -> Self {
        Self { surfaces: HashMap::new() }
    }

    /// Oublie les copies en attente (changement de scène : l'indice d'élément ne désigne plus la même source).
    pub(crate) fn forget_staged(&mut self) {
        for s in self.surfaces.values_mut() {
            s.staged = false;
        }
    }

    /// Demande l'image de `handle` (source de l'élément `item`). `immediate` : un seul temps (hors
    /// direct). Bloque jusqu'à la fin du travail sur l'acteur libobs.
    pub(crate) fn capture(
        &mut self,
        runtime: &ObsRuntime,
        handle: &SmartPointerSendable<*mut c::obs_source_t>,
        item: usize,
        max_width: u32,
        immediate: bool,
    ) -> Result<CaptureResult, String> {
        // SAFETY: `handle` garde la source en vie pendant tout l'appel bloquant.
        let raw = unsafe { handle.raw_ptr_unchecked() };
        let me = SendPtr(self as *mut PreviewGpu);
        let src = SendPtr(raw);
        let outcome = runtime.run_with_obs_result(move || {
            // Reliées en entier pour que la fermeture ne capture pas les pointeurs bruts un par un.
            let me = me;
            let src = src;
            catch_unwind(AssertUnwindSafe(|| {
                // SAFETY: sur l'acteur libobs ; `me` pointe vers `self`, bloqué en attente.
                unsafe { (*me.0).step(item, src.0, max_width, immediate) }
            }))
        });
        match outcome {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(_)) => Err("panique pendant la lecture de l'image".to_string()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// # Safety
    /// Sur l'acteur libobs ; `src` valide pendant l'appel.
    unsafe fn step(&mut self, item: usize, src: *mut c::obs_source_t, max_width: u32, immediate: bool) -> CaptureResult {
        let _graphics = GraphicsGuard::enter();
        let sw = c::obs_source_get_width(src);
        let sh = c::obs_source_get_height(src);
        let size = (sw, sh);
        let none = |note: String| CaptureResult { frame: None, source_size: size, note: Some(note) };
        if sw == 0 || sh == 0 || max_width == 0 {
            return none(format!("la source n'a pas encore de taille ({sw} x {sh})"));
        }
        let tw = sw.min(max_width);
        let th = ((u64::from(sh) * u64::from(tw)) / u64::from(sw)).max(1) as u32;
        let s = self.surfaces.entry(item).or_insert_with(Surfaces::empty);
        if s.texrender.is_null() || s.stage.is_null() || tw != s.width || th != s.height {
            s.destroy();
            s.texrender = c::gs_texrender_create(c::gs_color_format_GS_BGRA, c::gs_zstencil_format_GS_ZS_NONE);
            s.stage = c::gs_stagesurface_create(tw, th, c::gs_color_format_GS_BGRA);
            if s.texrender.is_null() || s.stage.is_null() {
                s.destroy();
                return none("création de la texture ou de la surface de transfert refusée".to_string());
            }
            s.width = tw;
            s.height = th;
        }

        let mut out = None;
        let mut note = None;
        // Temps 1 (direct) : lire la copie lancée à l'appel précédent, déjà terminée.
        if !immediate && s.staged {
            out = s.read(item);
            if out.is_none() {
                note = Some("lecture de la surface de transfert refusée".to_string());
            }
        }

        // Temps 2 : rendre la source dans la texture réduite et lancer la copie. La source est
        // déclarée visible le temps du rendu, comme le fait la capture d'écran d'OBS Studio.
        c::gs_texrender_reset(s.texrender);
        if c::gs_texrender_begin(s.texrender, s.width, s.height) {
            let zero: c::vec4 = std::mem::zeroed();
            c::gs_clear(c::GS_CLEAR_COLOR, &zero, 0.0, 0);
            // Repère en pixels de la source : la texture plus petite réduit l'image.
            c::gs_ortho(0.0, sw as f32, 0.0, sh as f32, -100.0, 100.0);
            c::gs_blend_state_push();
            c::gs_blend_function(c::gs_blend_type_GS_BLEND_ONE, c::gs_blend_type_GS_BLEND_ZERO);
            c::obs_source_inc_showing(src);
            c::obs_source_video_render(src);
            c::obs_source_dec_showing(src);
            c::gs_blend_state_pop();
            c::gs_texrender_end(s.texrender);
            let tex = c::gs_texrender_get_texture(s.texrender);
            if tex.is_null() {
                note = Some("le rendu n'a produit aucune texture".to_string());
            } else {
                c::gs_stage_texture(s.stage, tex);
                s.staged = true;
                if immediate {
                    out = s.read(item);
                    if out.is_none() {
                        note = Some("lecture de la surface de transfert refusée".to_string());
                    }
                }
            }
        } else {
            note = Some("rendu refusé (gs_texrender_begin a échoué)".to_string());
        }
        CaptureResult { frame: out, source_size: size, note }
    }
}
