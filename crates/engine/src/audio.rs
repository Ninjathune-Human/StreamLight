//! Choix du périphérique audio et conversion des niveaux : de la logique pure, testable sous Linux.

use crate::select::Device;

/// Indice du périphérique choisi par l'utilisateur et `true` si le choix a disparu.
///
/// Contrairement à la webcam, rien n'est filtré : NVIDIA Broadcast et les autres périphériques
/// virtuels sont des micros comme les autres. `None` veut dire « périphérique par défaut de Windows »
/// (aucun choix, ou choix disparu : repli sur le défaut).
pub fn pick_audio_device(devices: &[Device], preferred: Option<&str>) -> (Option<usize>, bool) {
    let Some(name) = preferred.map(str::trim).filter(|n| !n.is_empty()) else {
        return (None, false);
    };
    match devices.iter().position(|d| !d.disabled && !d.id.trim().is_empty() && d.id != "default" && d.name == name) {
        Some(i) => (Some(i), false),
        None => (None, true),
    }
}

/// Noms proposés à l'utilisateur : tous les périphériques utilisables, sauf l'entrée « par défaut » de libobs.
pub fn selectable_names(devices: &[Device]) -> Vec<String> {
    devices
        .iter()
        .filter(|d| !d.disabled && !d.id.trim().is_empty() && d.id != "default")
        .map(|d| d.name.clone())
        .collect()
}

/// Niveau d'un crête en dB (libobs : `-inf` pour le silence, 0 pour le plein) vers 0..1, sur 60 dB.
pub fn level_from_db(db: f32) -> f32 {
    if db.is_nan() || db <= -60.0 {
        return 0.0;
    }
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}
