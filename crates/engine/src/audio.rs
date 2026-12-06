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

/// Événement de diagnostic du vumètre, à écrire une seule fois dans le journal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MeterEvent {
    /// Premiers niveaux non nuls reçus ; la crête brute sert à confirmer l'unité (dB attendus).
    FirstLevels { raw_peak: f32 },
    /// Aucune mesure reçue 3 s après l'ouverture de la source.
    NoFrames,
}

/// Délai sans mesure après lequel on signale un vumètre muet.
pub const METER_SILENCE_MS: u64 = 3000;

/// Suivi d'une source mesurée : décide quand écrire « niveaux reçus » ou l'avertissement.
#[derive(Debug, Default, Clone)]
pub struct MeterDiag {
    opened_ms: Option<u64>,
    got_frames: bool,
    reported_levels: bool,
    reported_silence: bool,
}

impl MeterDiag {
    /// La source vient d'être ouverte (ou rouverte) à l'instant `now_ms`.
    pub fn opened(&mut self, now_ms: u64) {
        *self = Self { opened_ms: Some(now_ms), ..Self::default() };
    }

    /// Appelée à chaque relevé : `frames` mesures reçues depuis le dernier relevé et leur crête brute.
    pub fn observe(&mut self, now_ms: u64, frames: usize, raw_peak: f32) -> Option<MeterEvent> {
        let opened = self.opened_ms?;
        if frames > 0 {
            self.got_frames = true;
            if !self.reported_levels && raw_peak.is_finite() && raw_peak > -60.0 {
                self.reported_levels = true;
                return Some(MeterEvent::FirstLevels { raw_peak });
            }
        } else if !self.got_frames && !self.reported_silence && now_ms.saturating_sub(opened) >= METER_SILENCE_MS {
            self.reported_silence = true;
            return Some(MeterEvent::NoFrames);
        }
        None
    }
}
