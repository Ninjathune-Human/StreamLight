//! Format de la sortie vidéo : 4/3, 16/9 (celui d'origine) ou 21/9. La hauteur reste 1080, la largeur change ;
//! les positions des éléments sont des fractions du cadre et suivent sans conversion. Et réglages de la sortie vidéo :
//! définition envoyée, images par seconde, débit, luminosité d'un écran HDR.

use serde::{Deserialize, Serialize};

/// Un des trois formats de l'image diffusée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    /// 1440 x 1080.
    R4x3,
    /// 1920 x 1080 : le format d'origine, celui de qui ne règle rien.
    #[default]
    R16x9,
    /// 2560 x 1080.
    R21x9,
}

impl OutputFormat {
    pub const ALL: [OutputFormat; 3] = [OutputFormat::R4x3, OutputFormat::R16x9, OutputFormat::R21x9];

    /// Largeur et hauteur de l'image, en pixels.
    pub fn size(self) -> (u32, u32) {
        match self {
            OutputFormat::R4x3 => (1440, 1080),
            OutputFormat::R16x9 => (1920, 1080),
            OutputFormat::R21x9 => (2560, 1080),
        }
    }

    /// Identifiant échangé avec l'interface et enregistré.
    pub fn id(self) -> &'static str {
        match self {
            OutputFormat::R4x3 => "4:3",
            OutputFormat::R16x9 => "16:9",
            OutputFormat::R21x9 => "21:9",
        }
    }

    /// Lit un identifiant ; tout autre texte est refusé.
    pub fn from_id(id: &str) -> Option<OutputFormat> {
        OutputFormat::ALL.into_iter().find(|f| f.id() == id)
    }
}

/// Réglages de la sortie vidéo (section Vidéo), communs à toutes les scènes et à tous les profils.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoOutput {
    /// Hauteur de l'image envoyée, en pixels ; la composition reste à 1080.
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    /// Luminosité d'un écran HDR converti en SDR, de -100 à 100 ; 0 : conversion d'OBS. Sans effet sur un écran SDR.
    pub hdr_brightness: i32,
}

impl Default for VideoOutput {
    fn default() -> Self {
        Self { height: 1080, fps: 60, bitrate_kbps: 6000, hdr_brightness: 0 }
    }
}

impl VideoOutput {
    pub fn is_valid(self) -> bool {
        [720, 900, 1080].contains(&self.height)
            && [30, 60].contains(&self.fps)
            && (2000..=8000).contains(&self.bitrate_kbps)
            && (-100..=100).contains(&self.hdr_brightness)
    }

    /// Taille envoyée pour un canevas ; largeur multiple de 4, comme libobs l'impose.
    pub fn size(self, canvas: (u32, u32)) -> (u32, u32) {
        let width = f64::from(canvas.0 * self.height) / f64::from(canvas.1);
        ((width / 4.0).round() as u32 * 4, self.height)
    }

    /// Blanc de référence du filtre « hdr_tonemap_filter » d'OBS, en nits : 300 (son défaut) à 0, 100 au plus clair,
    /// 900 au plus sombre.
    pub fn sdr_white_nits(self) -> i64 {
        (300.0 * 3f64.powf(f64::from(-self.hdr_brightness) / 100.0)).round() as i64
    }
}
