//! Couleurs du tchat : lisibilité des pseudos sur le fond du panneau et palette de repli.

/// Fond du panneau (opaque ici ; la translucidité est appliquée au dessin) : `#121315`.
pub const PANEL_RGB: [u8; 3] = [18, 19, 21];
/// Opacité du fond du panneau, de 0 à 255 (0,74).
pub const PANEL_ALPHA: u8 = 189;
/// Couleur du texte : `#eceef0`.
pub const TEXT_RGB: [u8; 3] = [236, 238, 240];
/// Contraste minimal d'un pseudo sur le fond (seuil WCAG du texte courant).
pub const MIN_CONTRAST: f32 = 4.5;

/// Palette de repli, lisible sur le fond sombre (les couleurs proposées par Twitch aux comptes sans choix).
const PALETTE: [[u8; 3]; 15] = [
    [0xFF, 0x45, 0x00],
    [0x2E, 0x8B, 0x57],
    [0x1E, 0x90, 0xFF],
    [0xFF, 0x69, 0xB4],
    [0xDA, 0xA5, 0x20],
    [0x00, 0xFF, 0x7F],
    [0x9A, 0xCD, 0x32],
    [0xFF, 0x7F, 0x50],
    [0x5F, 0x9E, 0xA0],
    [0xD2, 0x69, 0x1E],
    [0x8A, 0x2B, 0xE2],
    [0xFF, 0x00, 0x00],
    [0xB2, 0x22, 0x22],
    [0x00, 0x00, 0xFF],
    [0xAD, 0xFF, 0x2F],
];

fn lin(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Luminance relative (WCAG) d'une couleur sRGB.
pub fn luminance(c: [u8; 3]) -> f32 {
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// Rapport de contraste (WCAG) entre deux couleurs, de 1 à 21.
pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Éclaircit une couleur trop sombre en la mélangeant au blanc, par pas, jusqu'au contraste minimal sur le fond
/// du panneau ; une couleur déjà lisible reste inchangée.
pub fn readable(c: [u8; 3]) -> [u8; 3] {
    if contrast(c, PANEL_RGB) >= MIN_CONTRAST {
        return c;
    }
    for step in 1..=100u32 {
        let t = step as f32 / 100.0;
        let m = |v: u8| (v as f32 + (255.0 - v as f32) * t).round() as u8;
        let out = [m(c[0]), m(c[1]), m(c[2])];
        if contrast(out, PANEL_RGB) >= MIN_CONTRAST {
            return out;
        }
    }
    [255, 255, 255]
}

/// Couleur de repli stable pour un identifiant (même identifiant, même couleur).
pub fn palette_color(seed: &str) -> [u8; 3] {
    // FNV-1a : stable d'une exécution à l'autre (le hachage de la bibliothèque standard ne l'est pas).
    let mut h: u32 = 0x811c_9dc5;
    for b in seed.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    PALETTE[(h as usize) % PALETTE.len()]
}

/// Lit `#RRGGBB` ; `None` si le format est autre.
pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Couleur du pseudo : celle de Twitch (éclaircie si elle est trop sombre), sinon la couleur stable de l'identifiant.
pub fn name_color(color: Option<&str>, user_id: &str) -> [u8; 3] {
    let base = color.and_then(parse_hex).unwrap_or_else(|| palette_color(user_id));
    readable(base)
}
