//! Poignée de fenêtre pour l'affichage natif du programme. Premier des deux modules `unsafe` du moteur (l'autre est `shader_source.rs`, exception approuvée le 2026-12-16).
//!
//! Depuis l'aperçu intégré à la fenêtre, plus aucune image n'est lue du GPU : libobs dessine le
//! programme lui-même dans une fenêtre enfant (voir `ObsEngine::native_preview_attach`). Il ne
//! reste ici que la création de la poignée de la fenêtre parente.

/// Poignée de fenêtre pour l'affichage natif du programme (cadre « Résultat » ou fenêtre détachée).
///
/// La création de poignée est le seul code non vérifié par le compilateur côté affichage : le contrat
/// est que le HWND reste vivant tant que l'affichage existe. L'appelant (`ObsEngine`) retire
/// l'affichage AVANT que la fenêtre soit détruite (`native_preview_detach`).
pub(crate) fn window_handle(hwnd: isize) -> libobs_wrapper::display::ObsWindowHandle {
    // SAFETY: voir ci-dessus ; la fenêtre Tauri est vivante jusqu'à la fin de `detach`.
    unsafe { libobs_wrapper::display::ObsWindowHandle::new_from_handle(hwnd as *mut std::ffi::c_void) }
}
