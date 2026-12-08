//! Réglages d'image de la webcam : luminosité, contraste, balance des blancs (du froid au chaud), chacun de -100 à 100,
//! traduits en réglages du filtre « color_filter » de libobs (v2 : brightness -1..1, contrast -4..4, color_multiply
//! en 0xAABBGGRR dont seul le rouge, le vert et le bleu comptent). Zéro partout : image strictement inchangée.

/// Les trois curseurs, en pas entiers de -100 à 100 (0 = neutre).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WebcamImage {
    pub brightness: i32,
    pub contrast: i32,
    pub warmth: i32,
}

/// Réglages du filtre libobs correspondants.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterSettings {
    pub brightness: f64,
    pub contrast: f64,
    pub color_multiply: u32,
}

/// Gain du canal le plus atténué à l'extrémité de la balance des blancs (65 % à ±100) et du vert (90 %).
const WARMTH_STRONG: f64 = 0.35;
const WARMTH_GREEN: f64 = 0.10;

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

impl WebcamImage {
    /// Valeurs ramenées dans -100..=100.
    pub fn clamped(self) -> WebcamImage {
        let c = |v: i32| v.clamp(-100, 100);
        WebcamImage { brightness: c(self.brightness), contrast: c(self.contrast), warmth: c(self.warmth) }
    }

    pub fn is_neutral(self) -> bool {
        self == WebcamImage::default()
    }

    /// Chaud : le bleu (et un peu le vert) est atténué, donc plus de rouge en proportion ; froid : le rouge l'est.
    pub fn filter_settings(self) -> FilterSettings {
        let s = self.clamped();
        let t = f64::from(s.warmth.abs()) / 100.0;
        let gain = |k: f64| (255.0 * (1.0 - k * t)).round() as u32;
        let (r, g, b) = if s.warmth >= 0 { (255, gain(WARMTH_GREEN), gain(WARMTH_STRONG)) } else { (gain(WARMTH_STRONG), gain(WARMTH_GREEN), 255) };
        FilterSettings {
            brightness: round4(f64::from(s.brightness) / 100.0 * 0.5),
            contrast: round4(f64::from(s.contrast) / 100.0 * 0.75),
            color_multiply: (b << 16) | (g << 8) | r,
        }
    }

    /// Réglages du filtre en JSON (clés de libobs), pour sa création et ses mises à jour.
    pub fn filter_json(self) -> String {
        let f = self.filter_settings();
        serde_json::json!({ "brightness": f.brightness, "contrast": f.contrast, "color_multiply": f.color_multiply }).to_string()
    }
}
