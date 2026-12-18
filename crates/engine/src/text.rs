//! Texte de la vidéo : les calques Texte et Compte à rebours sont dessinés par le moteur de texte de StreamLight
//! (`studio-chat-render` : cosmic-text, tiny-skia, polices Archivo embarquées plus celles du système), pas par la
//! source de texte de Windows. L'image, à la taille exacte du cadre, est posée par une `image_source` sans mise à
//! l'échelle, comme le panneau du tchat (deux fichiers PNG alternés : jamais de fichier lu à moitié écrit).
//!
//! Ce module est pur (sans libobs) : cadre en pixels, taille calculée pour un ancien calque, écriture du PNG.

use std::path::{Path, PathBuf};

use studio_chat_render::{encode_png, Image, TextRenderer, TextRequest};
use studio_core::scene::Transform;
use studio_core::text_style::{TextStyle, DEFAULT_FONT, MAX_SIZE, MIN_SIZE};

use crate::to_canvas_rect;

/// Police par défaut des textes (voir `studio_core::text_style`).
pub const TEXT_FACE: &str = DEFAULT_FONT;
/// Taille minimale et maximale, en pixels d'un canevas de 1080 px de haut.
pub const MIN_FONT_PX: u32 = MIN_SIZE;
pub const MAX_FONT_PX: u32 = MAX_SIZE;

/// Position du cadre (coin haut gauche) et largeur, en pixels du canevas. La hauteur n'en fait pas partie : elle suit
/// le texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextFrame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
}

/// Cadre d'un élément (transform normalisé) sur un canevas ; la largeur est d'au moins un pixel.
pub fn text_frame(t: Transform, canvas: (u32, u32)) -> TextFrame {
    let (x, y, w, _) = to_canvas_rect(t, canvas.0, canvas.1);
    TextFrame { x: x as i32, y: y as i32, width: (w as u32).max(1) }
}

/// Style à dessiner : la taille réglée si elle existe, sinon (ancien calque) la plus grande taille dont la ligne tient dans la
/// hauteur du cadre et pour laquelle le texte tient sur une ligne dans sa largeur.
pub fn effective_style(r: &mut TextRenderer, text: &str, style: &TextStyle, t: Transform, canvas: (u32, u32)) -> TextStyle {
    if style.size.is_some() {
        return style.clone().normalized();
    }
    let (_, _, w, h) = to_canvas_rect(t, canvas.0, canvas.1);
    let size = r.fit_size(text, style, (w as u32).max(1), (h as u32).max(1), canvas.1);
    TextStyle { size: Some(size), ..style.clone() }.normalized()
}

/// Un texte prêt à dessiner : style définitif, couleur et cadre.
pub struct TextDraw<'a> {
    pub text: &'a str,
    pub style: &'a TextStyle,
    pub color: [u8; 3],
    pub width: u32,
    pub canvas_height: u32,
}

/// Dessine un texte avec le moteur de texte donné.
pub fn render_text(r: &mut TextRenderer, d: &TextDraw<'_>) -> studio_chat_render::TextRender {
    r.render(&TextRequest { text: d.text, style: d.style, width: d.width, canvas_height: d.canvas_height, color: d.color })
}

/// Nom de fichier sûr : lettres, chiffres et tirets seulement (les autres caractères deviennent des tirets).
fn safe_stem(stem: &str) -> String {
    let s: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    if s.is_empty() {
        "texte".to_string()
    } else {
        s
    }
}

/// Écrit l'image dans `<dossier>/<nom>-a.png` ou `-b.png` (`b` : second fichier) et rend le chemin. Le dossier est créé
/// au besoin ; le nom ne peut jamais en sortir.
pub fn write_text_png(dir: &Path, stem: &str, second: bool, img: &Image) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("dossier des textes : {e}"))?;
    let path = dir.join(format!("{}-{}.png", safe_stem(stem), if second { "b" } else { "a" }));
    let bytes = encode_png(img)?;
    std::fs::write(&path, bytes).map_err(|e| format!("écriture du texte : {e}"))?;
    Ok(path)
}

/// Début du nom des fichiers d'un calque : un condensat de la clé de la scène (jamais de caractère douteux, deux scènes
/// ne partagent pas de fichier) suivi du rang du calque.
pub fn stem_for(scene_key: &str, index: usize) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in scene_key.bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    format!("t{h:08x}-{index}")
}
