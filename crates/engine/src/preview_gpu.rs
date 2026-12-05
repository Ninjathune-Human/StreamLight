//! Lecture d'une image d'une source libobs pour l'aperçu. SEUL MODULE `unsafe` DU MOTEUR.
//!
//! STATUT : écrit d'après les déclarations du crate `libobs` 6.0.1 (bindings Windows) et la
//! méthode du code de capture d'écran d'OBS Studio (texrender, surface de transfert). NON COMPILÉ
//! ni exécuté ici : seul un essai sous Windows peut le valider.
//!
//! Principe, pensé pour ne jamais gêner le direct :
//! - une seule source par appel, à 500 ms d'intervalle au plus rapide, en deux temps : l'appel N
//!   rend la source dans une texture réduite (640 px au plus) et la copie vers une surface de
//!   transfert ; l'appel N+1 lit cette surface (la copie est alors terminée, donc aucune attente
//!   du GPU) puis prépare l'image suivante ;
//! - tout passe par l'acteur libobs du wrapper (`run_with_obs_result`), jamais depuis un autre fil ;
//! - le contexte graphique (`obs_enter_graphics`) est tenu le temps de quelques appels et rendu
//!   par un garde, même en cas de panique ;
//! - aucune panique ne sort : `catch_unwind` autour du travail ;
//! - les objets graphiques ne sont détruits qu'en changeant de taille : à la fermeture ils sont
//!   laissés, car les détruire après l'arrêt de libobs serait pire.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use libobs_wrapper::runtime::ObsRuntime;
use libobs_wrapper::sys as c;
use libobs_wrapper::unsafe_send::SmartPointerSendable;

/// Image lue : BGRA, sans marge de ligne, pour l'élément `item`.
pub(crate) struct RawFrame {
    pub item: usize,
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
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

pub(crate) struct PreviewGpu {
    texrender: *mut c::gs_texrender_t,
    stage: *mut c::gs_stagesurf_t,
    width: u32,
    height: u32,
    /// Élément dont l'image attend dans la surface de transfert.
    staged_item: Option<usize>,
}

// SAFETY: les pointeurs ne sont utilisés que dans `step`, sur l'acteur libobs, sous le contexte
// graphique, et `PreviewGpu` n'est touché que par `&mut self` (un seul appel à la fois).
unsafe impl Send for PreviewGpu {}

impl PreviewGpu {
    pub(crate) fn new() -> Self {
        Self { texrender: ptr::null_mut(), stage: ptr::null_mut(), width: 0, height: 0, staged_item: None }
    }

    /// Demande l'image de `handle` (source de l'élément `item`). `Ok(None)` : rien à montrer
    /// maintenant. Bloque jusqu'à la fin du travail sur l'acteur libobs.
    pub(crate) fn capture(
        &mut self,
        runtime: &ObsRuntime,
        handle: &SmartPointerSendable<*mut c::obs_source_t>,
        item: usize,
        max_width: u32,
    ) -> Result<Option<RawFrame>, String> {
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
                unsafe { (*me.0).step(item, src.0, max_width) }
            }))
        });
        match outcome {
            Ok(Ok(frame)) => Ok(frame),
            Ok(Err(_)) => Err("panique pendant la lecture de l'image".to_string()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// # Safety
    /// Sur l'acteur libobs ; `src` valide pendant l'appel.
    unsafe fn step(&mut self, item: usize, src: *mut c::obs_source_t, max_width: u32) -> Option<RawFrame> {
        let _graphics = GraphicsGuard::enter();
        let sw = c::obs_source_get_width(src);
        let sh = c::obs_source_get_height(src);
        if sw == 0 || sh == 0 || max_width == 0 {
            return None;
        }
        let tw = sw.min(max_width);
        let th = ((u64::from(sh) * u64::from(tw)) / u64::from(sw)).max(1) as u32;
        if self.texrender.is_null() || self.stage.is_null() || tw != self.width || th != self.height {
            self.destroy_objects();
            self.texrender = c::gs_texrender_create(c::gs_color_format_GS_BGRA, c::gs_zstencil_format_GS_ZS_NONE);
            self.stage = c::gs_stagesurface_create(tw, th, c::gs_color_format_GS_BGRA);
            if self.texrender.is_null() || self.stage.is_null() {
                self.destroy_objects();
                return None;
            }
            self.width = tw;
            self.height = th;
        }

        // Temps 1 : lire l'image préparée à l'appel précédent (copie déjà terminée).
        let mut out = None;
        if let Some(prev) = self.staged_item.take() {
            let mut data: *mut u8 = ptr::null_mut();
            let mut linesize: u32 = 0;
            if c::gs_stagesurface_map(self.stage, &mut data, &mut linesize) {
                if !data.is_null() {
                    let row = self.width as usize * 4;
                    let mut bgra = Vec::with_capacity(row * self.height as usize);
                    for y in 0..self.height as usize {
                        let line = std::slice::from_raw_parts(data.add(y * linesize as usize), row);
                        bgra.extend_from_slice(line);
                    }
                    out = Some(RawFrame { item: prev, width: self.width, height: self.height, bgra });
                }
                c::gs_stagesurface_unmap(self.stage);
            }
        }

        // Temps 2 : rendre la source dans la texture réduite et lancer la copie vers la surface.
        c::gs_texrender_reset(self.texrender);
        if c::gs_texrender_begin(self.texrender, self.width, self.height) {
            let zero: c::vec4 = std::mem::zeroed();
            c::gs_clear(c::GS_CLEAR_COLOR, &zero, 0.0, 0);
            // Repère en pixels de la source : la texture plus petite réduit l'image.
            c::gs_ortho(0.0, sw as f32, 0.0, sh as f32, -100.0, 100.0);
            c::gs_blend_state_push();
            c::gs_blend_function(c::gs_blend_type_GS_BLEND_ONE, c::gs_blend_type_GS_BLEND_ZERO);
            c::obs_source_video_render(src);
            c::gs_blend_state_pop();
            c::gs_texrender_end(self.texrender);
            let tex = c::gs_texrender_get_texture(self.texrender);
            if !tex.is_null() {
                c::gs_stage_texture(self.stage, tex);
                self.staged_item = Some(item);
            }
        }
        out
    }

    /// # Safety
    /// Sous le contexte graphique.
    unsafe fn destroy_objects(&mut self) {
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
        self.staged_item = None;
    }
}
