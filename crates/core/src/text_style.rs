//! Style d'un calque de texte (Texte et Compte à rebours) : taille, police, gras, italique, souligné, couleur,
//! alignement. Le modèle est pur : la mise en page et le dessin sont dans `studio-chat-render`.
//!
//! Tous les champs du fichier des scènes sont facultatifs : un calque enregistré sans réglage reçoit les valeurs par
//! défaut, et sa taille est calculée à la première lecture (voir `studio-app`, migration des textes).

/// Hauteur de canevas pour laquelle la taille est donnée (la taille suit la hauteur réelle du canevas).
pub const REFERENCE_HEIGHT: u32 = 1080;
/// Taille minimale et maximale, en pixels d'un canevas de 1080 px de haut.
pub const MIN_SIZE: u32 = 8;
pub const MAX_SIZE: u32 = 400;
/// Taille d'un texte sans réglage de taille (jamais utilisée pour un texte déjà migré).
pub const DEFAULT_SIZE: u32 = 72;
/// Police par défaut (présente sur Windows 10 et 11) ; repli : Archivo, embarquée.
pub const DEFAULT_FONT: &str = "Segoe UI";
/// Police embarquée, toujours disponible.
pub const FALLBACK_FONT: &str = "Archivo";
/// Couleur de texte sans thème de fond.
pub const DEFAULT_COLOR: &str = "#f2efe9";
/// Longueur maximale du nom d'une police, en caractères.
pub const MAX_FONT_CHARS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    Left,
    #[default]
    Center,
    Right,
}

impl TextAlign {
    pub fn as_str(self) -> &'static str {
        match self {
            TextAlign::Left => "left",
            TextAlign::Center => "center",
            TextAlign::Right => "right",
        }
    }

    pub fn parse(s: &str) -> Option<TextAlign> {
        match s {
            "left" => Some(TextAlign::Left),
            "center" => Some(TextAlign::Center),
            "right" => Some(TextAlign::Right),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextStyle {
    /// Taille en pixels d'un canevas de 1080 px de haut ; `None` : pas encore calculée (ancien fichier).
    pub size: Option<u32>,
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// `#rrggbb` en minuscules ; `None` : couleur de texte du thème du fond, sinon `DEFAULT_COLOR`.
    pub color: Option<String>,
    pub align: TextAlign,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle { size: None, font: DEFAULT_FONT.to_string(), bold: true, italic: false, underline: false, color: None, align: TextAlign::Center }
    }
}

impl TextStyle {
    /// Vrai pour le style d'un calque sans aucun réglage (il n'est pas écrit dans le fichier).
    pub fn is_default(&self) -> bool {
        *self == TextStyle::default()
    }

    /// Taille réelle : celle du réglage bornée, ou la taille par défaut tant qu'elle n'est pas calculée.
    pub fn size_or_default(&self) -> u32 {
        self.size.unwrap_or(DEFAULT_SIZE).clamp(MIN_SIZE, MAX_SIZE)
    }

    /// Valeurs bornées : taille de 8 à 400, police non vide de 100 caractères au plus, couleur valide ou `None`.
    pub fn normalized(mut self) -> TextStyle {
        self.size = self.size.map(|s| s.clamp(MIN_SIZE, MAX_SIZE));
        let font: String = self.font.trim().chars().filter(|c| !c.is_control()).take(MAX_FONT_CHARS).collect();
        self.font = if font.is_empty() { DEFAULT_FONT.to_string() } else { font };
        self.color = self.color.as_deref().and_then(normalize_hex);
        self
    }
}

/// `#rrggbb` en minuscules d'après `#rgb` ou `#rrggbb` (avec ou sans `#`), sinon `None`.
pub fn normalize_hex(raw: &str) -> Option<String> {
    let [r, g, b] = parse_hex(raw)?;
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

/// Composantes d'une couleur `#rgb` ou `#rrggbb` (avec ou sans `#`).
pub fn parse_hex(raw: &str) -> Option<[u8; 3]> {
    let t = raw.trim();
    let hex = t.strip_prefix('#').unwrap_or(t);
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = |s: &str| u8::from_str_radix(s, 16).ok();
    match hex.len() {
        6 => Some([v(&hex[0..2])?, v(&hex[2..4])?, v(&hex[4..6])?]),
        3 => {
            let d = |i: usize| v(&hex[i..i + 1]).map(|n| n * 17);
            Some([d(0)?, d(1)?, d(2)?])
        }
        _ => None,
    }
}

/// Couleur dessinée : celle du style, sinon celle du thème du fond, sinon `DEFAULT_COLOR`.
pub fn resolve_color(style: &TextStyle, theme_color: Option<&str>) -> [u8; 3] {
    style
        .color
        .as_deref()
        .and_then(parse_hex)
        .or_else(|| theme_color.and_then(parse_hex))
        .or_else(|| parse_hex(DEFAULT_COLOR))
        .unwrap_or([0xf2, 0xef, 0xe9])
}

/// Texte d'un calque Texte : son contenu et son style.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextBody {
    pub text: String,
    pub style: TextStyle,
}

impl From<&str> for TextBody {
    fn from(text: &str) -> Self {
        TextBody { text: text.to_string(), style: TextStyle::default() }
    }
}

impl From<String> for TextBody {
    fn from(text: String) -> Self {
        TextBody { text, style: TextStyle::default() }
    }
}
