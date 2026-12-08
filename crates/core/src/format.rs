//! Format de la sortie vidéo : 4/3, 16/9 (celui d'origine) ou 21/9. La hauteur reste 1080, la largeur change ;
//! les positions des éléments sont des fractions du cadre et suivent sans conversion.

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
