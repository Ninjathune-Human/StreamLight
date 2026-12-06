//! Aperçu de l'écran et de la webcam : la partie sans libobs (budget de coût, encodage JPEG).
//! La partie qui touche à libobs est dans `preview_gpu.rs` (Windows seulement).

use std::collections::VecDeque;

/// Hors direct : grande image, bonne qualité (la machine n'a rien d'autre à faire).
pub const IDLE_MAX_WIDTH: u32 = 1280;
pub const IDLE_JPEG_QUALITY: u8 = 78;
/// Pendant un direct : petite image, budget bas pour ne faire perdre aucune image au flux.
pub const LIVE_MAX_WIDTH: u32 = 960;
pub const LIVE_JPEG_QUALITY: u8 = 70;
/// Qualité JPEG des images factices et par défaut.
pub const PREVIEW_JPEG_QUALITY: u8 = IDLE_JPEG_QUALITY;

/// Largeur maximale et qualité JPEG selon que le direct est en cours.
pub fn quality_for(live: bool) -> (u32, u8) {
    if live {
        (LIVE_MAX_WIDTH, LIVE_JPEG_QUALITY)
    } else {
        (IDLE_MAX_WIDTH, IDLE_JPEG_QUALITY)
    }
}

/// Résultat d'une demande d'aperçu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewOutcome {
    /// Image JPEG de l'élément `item` de la scène à l'antenne.
    Frame { item: usize, jpeg: Vec<u8> },
    /// Pas d'image pour l'instant (première demande, source sans image).
    Waiting,
    /// Cette source ne peut pas être aperçue (lecture impossible plusieurs fois de suite), avec la raison ; le reste de l'aperçu continue.
    Unavailable { item: usize, reason: String },
    /// Aperçu coupé ou indisponible, avec la raison à montrer.
    Off(String),
}

/// Budget de coût : coupe l'aperçu s'il ralentit la machine. Un appel (rendu, copie, encodage,
/// attente de libobs) qui dépasse `SLOW_MS` trois fois de suite, ou une moyenne des huit derniers
/// appels au-dessus de `MEAN_MS`, déclenche la coupure.
#[derive(Debug, Default)]
pub struct PreviewBudget {
    recent: VecDeque<f64>,
    slow_in_a_row: u32,
}

impl PreviewBudget {
    pub const SLOW_MS: f64 = 40.0;
    pub const MEAN_MS: f64 = 20.0;
    const WINDOW: usize = 8;

    pub fn new() -> Self {
        Self::default()
    }

    /// Enregistre la durée d'un appel ; vrai si l'aperçu doit être coupé.
    pub fn record(&mut self, ms: f64) -> bool {
        if self.recent.len() == Self::WINDOW {
            self.recent.pop_front();
        }
        self.recent.push_back(ms);
        if ms > Self::SLOW_MS {
            self.slow_in_a_row += 1;
        } else {
            self.slow_in_a_row = 0;
        }
        let mean = self.recent.iter().sum::<f64>() / self.recent.len() as f64;
        self.slow_in_a_row >= 3 || (self.recent.len() == Self::WINDOW && mean > Self::MEAN_MS)
    }

    pub fn reset(&mut self) {
        self.recent.clear();
        self.slow_in_a_row = 0;
    }
}

/// Échelle horizontale d'un élément de scène : -1 retourne l'image (miroir). Avec des bornes en
/// `ScaleInner`, libobs 32.1 conserve le signe de l'échelle et garde l'élément à sa place dans
/// sa boîte (`calculate_bounds_data`, « Makes the item stay in-place in the box if flipped »).
pub fn item_scale(mirror: bool) -> (f32, f32) {
    (if mirror { -1.0 } else { 1.0 }, 1.0)
}

/// Retourne une image BGRA horizontalement, sur place (aperçu intégré d'une webcam en miroir).
/// Sans effet si le tampon est plus court que `width * height * 4` octets.
pub fn mirror_bgra_horizontal(bgra: &mut [u8], width: u32, height: u32) {
    let row = width as usize * 4;
    if row == 0 || bgra.len() < row * height as usize {
        return;
    }
    for line in bgra.chunks_exact_mut(row).take(height as usize) {
        let (mut l, mut r) = (0, width as usize - 1);
        while l < r {
            for k in 0..4 {
                line.swap(l * 4 + k, r * 4 + k);
            }
            l += 1;
            r -= 1;
        }
    }
}

/// Encode une image BGRA (4 octets par pixel, sans marge de ligne) en JPEG. `None` si les
/// dimensions sont nulles, trop grandes pour le format ou incohérentes avec la taille du tampon.
pub fn encode_bgra_jpeg(bgra: &[u8], width: u32, height: u32, quality: u8) -> Option<Vec<u8>> {
    let (w, h) = (u16::try_from(width).ok()?, u16::try_from(height).ok()?);
    if w == 0 || h == 0 || bgra.len() < width as usize * height as usize * 4 {
        return None;
    }
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    for px in bgra.chunks_exact(4).take(width as usize * height as usize) {
        rgb.extend_from_slice(&[px[2], px[1], px[0]]);
    }
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, quality).encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb).ok()?;
    Some(out)
}

/// Limite le journal des redimensionnements de la fenêtre native : une ligne au plus par intervalle,
/// et la dernière taille n'est jamais perdue (`flush` à la fermeture).
#[derive(Debug, Default)]
pub struct SizeLog {
    last: Option<std::time::Instant>,
    pending: Option<(u32, u32)>,
}

impl SizeLog {
    pub const INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);

    /// Note une taille ; rend `Some(taille)` quand il faut écrire une ligne maintenant.
    pub fn note(&mut self, now: std::time::Instant, width: u32, height: u32) -> Option<(u32, u32)> {
        let due = self.last.is_none_or(|t| now.duration_since(t) >= Self::INTERVAL);
        if due {
            self.last = Some(now);
            self.pending = None;
            Some((width, height))
        } else {
            self.pending = Some((width, height));
            None
        }
    }

    /// Dernière taille non écrite, s'il y en a une.
    pub fn flush(&mut self) -> Option<(u32, u32)> {
        self.last = None;
        self.pending.take()
    }
}
