//! Texte de la vidéo : la source `text_gdiplus` est rendue à sa taille finale, jamais agrandie.
//!
//! Sans réglage de police, libobs rend le texte avec sa police par défaut (petite) puis l'élément est agrandi à
//! sa boîte (`ScaleInner`) : le texte devient flou. On choisit donc une taille de police telle que la source
//! rendue soit au moins aussi haute que la boîte ; l'ajustement ne fait alors que réduire.
//!
//! Lu dans libobs 32.1.0 (`plugins/obs-text/gdiplus/obs-text.cpp`) : l'objet `font` porte `face`, `size`, `flags`
//! (bit 1 gras, bit 2 italique...) et `style` (non lu par la source) ; `size` devient `lfHeight` d'un LOGFONT
//! (hauteur de cellule positive), la clé `antialiasing` vaut vrai par défaut. Le rapport entre la hauteur de la
//! source rendue et `size` est pris à 1,0 : c'est la borne basse (avec une police sans interligne, la hauteur de
//! ligne GDI+ vaut la hauteur de cellule ; elle peut être plus grande, jamais plus petite). Se tromper dans ce
//! sens ne fait que réduire un peu plus le texte, il reste net.

use studio_core::scene::Transform;

use crate::to_canvas_rect;

/// Police des titres, sous-titres et comptes à rebours (présente sur Windows 10 et 11).
pub const TEXT_FACE: &str = "Segoe UI Semibold";
/// Style annoncé avec la police (information, non lue par la source).
pub const TEXT_STYLE: &str = "Regular";
/// Taille de police minimale et maximale, en pixels du canevas.
pub const MIN_FONT_PX: u32 = 8;
pub const MAX_FONT_PX: u32 = 1024;
/// Hauteur de la source rendue divisée par la taille de police (borne basse).
pub const LINE_HEIGHT_RATIO: f32 = 1.0;

/// Hauteur, en pixels, que la source rendue aura au moins pour cette taille de police.
pub fn rendered_height(size: u32) -> f32 {
    size as f32 * LINE_HEIGHT_RATIO
}

/// Taille de police pour une boîte de cette hauteur en pixels du canevas. Valeur non finie ou nulle : minimum.
pub fn font_size_for_box(box_height_px: f32) -> u32 {
    if !box_height_px.is_finite() || box_height_px <= 0.0 {
        return MIN_FONT_PX;
    }
    let size = (box_height_px / LINE_HEIGHT_RATIO).ceil();
    (size as u32).clamp(MIN_FONT_PX, MAX_FONT_PX)
}

/// Taille de police pour la boîte d'un élément (transform normalisé) sur un canevas de cette hauteur.
pub fn font_size_for_transform(t: Transform, canvas_h: u32) -> u32 {
    let (_, _, _, h) = to_canvas_rect(t, 1, canvas_h);
    font_size_for_box(h)
}

fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Réglages JSON de `text_gdiplus` : texte, police (objet `font`) et anticrénelage.
pub fn text_settings_json(text: &str, size: u32) -> String {
    let mut out = String::from("{\"text\":");
    push_json_string(&mut out, text);
    out.push_str(",\"font\":{\"face\":");
    push_json_string(&mut out, TEXT_FACE);
    out.push_str(",\"style\":");
    push_json_string(&mut out, TEXT_STYLE);
    out.push_str(&format!(",\"size\":{size},\"flags\":0}},\"antialiasing\":true}}"));
    out
}
