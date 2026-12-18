//! Réglages d'image de la webcam : luminosité, contraste, balance des blancs (du froid au chaud) et teinte (du vert au
//! magenta), chacun de -100 à 100, traduits en réglages du filtre de couleur de libobs, version 2 (brightness -1..1,
//! contrast -4..4, color_multiply en 0xAABBGGRR dont seul le rouge, le vert et le bleu comptent). Zéro partout : image
//! strictement inchangée.

/// Identifiant du filtre de couleur version 2. libobs 32.1.0 (`libobs/obs-module.c`, ligne 1046) donne à une source
/// enregistrée avec `.version = 2` l'identifiant « <id>_v<version> ». L'identifiant nu « color_filter » est la
/// version 1 (obsolète, lit la clé `color`) : elle ignore `color_multiply`, donc la balance des blancs.
pub const COLOR_FILTER_ID: &str = "color_filter_v2";

/// Les quatre curseurs, en pas entiers de -100 à 100 (0 = neutre).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WebcamImage {
    pub brightness: i32,
    pub contrast: i32,
    pub warmth: i32,
    /// Vert (négatif) / magenta (positif).
    pub tint: i32,
}

/// Réglages du filtre libobs correspondants.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterSettings {
    pub brightness: f64,
    pub contrast: f64,
    pub color_multiply: u32,
}

/// Gain du canal le plus atténué à l'extrémité de la balance des blancs (65 % à ±100) et du vert (90 %).
/// Le filtre convertit `color_multiply` de sRGB en linéaire (`vec4_from_rgba_srgb`) : ces gains d'octets donnent
/// donc, à l'écran, une atténuation plus marquée que leur valeur brute.
const WARMTH_STRONG: f64 = 0.35;
const WARMTH_GREEN: f64 = 0.10;
/// Teinte : à ±100, le canal atténué (le vert côté magenta, le rouge et le bleu côté vert) garde 65 %, comme la
/// balance des blancs. Les deux axes se multiplient dans `color_multiply`.
const TINT_STRONG: f64 = 0.35;

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

impl WebcamImage {
    /// Valeurs ramenées dans -100..=100.
    pub fn clamped(self) -> WebcamImage {
        let c = |v: i32| v.clamp(-100, 100);
        WebcamImage { brightness: c(self.brightness), contrast: c(self.contrast), warmth: c(self.warmth), tint: c(self.tint) }
    }

    pub fn is_neutral(self) -> bool {
        self == WebcamImage::default()
    }

    /// Chaud : le bleu (et un peu le vert) est atténué, donc plus de rouge en proportion ; froid : le rouge l'est.
    /// Vert : le rouge et le bleu sont atténués ; magenta : le vert l'est. Gains multipliés canal par canal.
    pub fn filter_settings(self) -> FilterSettings {
        let s = self.clamped();
        let t = f64::from(s.warmth.abs()) / 100.0;
        let u = f64::from(s.tint.abs()) / 100.0;
        let (mut r, mut g, mut b) = if s.warmth >= 0 { (1.0, 1.0 - WARMTH_GREEN * t, 1.0 - WARMTH_STRONG * t) } else { (1.0 - WARMTH_STRONG * t, 1.0 - WARMTH_GREEN * t, 1.0) };
        if s.tint < 0 {
            r *= 1.0 - TINT_STRONG * u;
            b *= 1.0 - TINT_STRONG * u;
        } else {
            g *= 1.0 - TINT_STRONG * u;
        }
        let byte = |k: f64| (255.0 * k).round() as u32;
        FilterSettings {
            brightness: round4(f64::from(s.brightness) / 100.0 * 0.5),
            contrast: round4(f64::from(s.contrast) / 100.0 * 0.75),
            color_multiply: (byte(b) << 16) | (byte(g) << 8) | byte(r),
        }
    }

    /// Réglages du filtre en JSON (clés de libobs), pour sa création et ses mises à jour.
    pub fn filter_json(self) -> String {
        let f = self.filter_settings();
        serde_json::json!({ "brightness": f.brightness, "contrast": f.contrast, "color_multiply": f.color_multiply }).to_string()
    }
}
