//! Compteurs d'images de libobs, ceux de la fenêtre Statistiques d'OBS. TROISIÈME ET DERNIER MODULE `unsafe` DU
//! MOTEUR, avec `preview_gpu.rs` et `shader_source.rs` (exception approuvée par l'utilisateur le 2026-12-24 :
//! libobs-wrapper 10.0.2 n'expose pas ces compteurs).
//!
//! Contrat de sûreté : quatre lectures de compteurs (`obs.h` et `media-io/video-io.h` d'OBS 32.1), sans argument
//! ou avec le `video_t` principal rendu par `obs_get_video`, qui vit autant que libobs. N'appeler qu'entre le
//! démarrage et l'arrêt de libobs (l'appelant, `ObsEngine`, possède le contexte). OBS les lit lui-même depuis le
//! fil de son interface.

/// Images depuis le démarrage de libobs : en retard au rendu et ignorées par l'encodage, sur leurs totaux.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FrameCounters {
    pub rendered: u32,
    pub lagged: u32,
    pub encoded: u32,
    pub skipped: u32,
}

pub(crate) fn frame_counters() -> FrameCounters {
    // SAFETY: voir le contrat en tête du module ; libobs est démarré tant que `ObsEngine` existe.
    unsafe {
        let video = libobs::obs_get_video();
        let (encoded, skipped) = if video.is_null() {
            (0, 0)
        } else {
            (
                libobs::video_output_get_total_frames(video),
                libobs::video_output_get_skipped_frames(video),
            )
        };
        FrameCounters {
            rendered: libobs::obs_get_total_frames(),
            lagged: libobs::obs_get_lagged_frames(),
            encoded,
            skipped,
        }
    }
}

impl FrameCounters {
    /// Écart depuis un relevé antérieur (les compteurs ne font que croître ; un retour en arrière donne 0).
    pub fn since(self, start: FrameCounters) -> FrameCounters {
        FrameCounters {
            rendered: self.rendered.saturating_sub(start.rendered),
            lagged: self.lagged.saturating_sub(start.lagged),
            encoded: self.encoded.saturating_sub(start.encoded),
            skipped: self.skipped.saturating_sub(start.skipped),
        }
    }

    /// Ligne de journal, en pourcentages comme la fenêtre Statistiques d'OBS.
    pub fn summary(self) -> String {
        let pct = |n: u32, total: u32| {
            if total == 0 {
                0.0
            } else {
                f64::from(n) * 100.0 / f64::from(total)
            }
        };
        format!(
            "images en retard au rendu : {} sur {} ({:.1} %) ; ignorées à l'encodage : {} sur {} ({:.1} %)",
            self.lagged,
            self.rendered,
            pct(self.lagged, self.rendered),
            self.skipped,
            self.encoded,
            pct(self.skipped, self.encoded)
        )
    }
}
