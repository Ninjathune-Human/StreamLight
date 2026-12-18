//! Textes dessinés pour la vue Plan, et migration des anciens calques.
//!
//! La vue Plan affiche l'image que renvoie `render_text` : celle que le moteur de diffusion pose à l'antenne, dessinée
//! par les mêmes fonctions (`studio_engine::text`) avec le même moteur de texte (`studio_chat_render`). Ce que l'on
//! voit en Plan est donc exactement ce qui part à l'antenne.

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use studio_chat_render::{encode_png, shared_text_renderer};
use studio_core::scene::{ItemKind, Scene, Transform};
use studio_core::theme::Theme;
use studio_core::text_style::resolve_color;
use studio_engine::text::{effective_style, render_text, text_frame, TextDraw};

use crate::dto::MAX_TEXT_CHARS;
use crate::dto_style::TextStyleDto;
use crate::error::CommandError;

/// Demande de dessin d'un calque pour le Plan : le texte (pour un compte à rebours : la durée écrite `MM:SS`), son
/// style, la largeur du cadre (fraction du cadre) et, seulement pour un ancien calque sans taille, sa hauteur.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextPreviewRequest {
    pub text: String,
    #[serde(default)]
    pub style: TextStyleDto,
    pub w: f64,
    #[serde(default)]
    pub h: f64,
    /// Thème du fond de la scène : sa couleur de texte sert aux textes sans couleur propre.
    #[serde(default)]
    pub theme: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextPreviewDto {
    /// Image PNG en base64, à la taille exacte du cadre en pixels du canevas.
    pub png: String,
    pub width: u32,
    pub height: u32,
    pub lines: usize,
    pub line_height: u32,
    /// Taille définitive (celle du style, ou calculée pour un ancien calque).
    pub size: u32,
    /// Couleur dessinée, `#rrggbb`.
    pub color: String,
}

fn finite(v: f64, default: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        default
    }
}

/// Dessine un calque comme le fait le moteur de diffusion, sur un canevas de cette taille.
pub fn render_preview(req: &TextPreviewRequest, canvas: (u32, u32), themes: &[Theme]) -> Result<TextPreviewDto, CommandError> {
    let text: String = req.text.chars().take(MAX_TEXT_CHARS).collect();
    let t = Transform { x: 0.0, y: 0.0, w: finite(req.w, 1.0) as f32, h: finite(req.h, 0.1) as f32 };
    let theme_color = req.theme.as_deref().and_then(|id| themes.iter().find(|th| th.id == id)).and_then(|th| th.text_color.as_deref());
    let mut r = shared_text_renderer().lock().unwrap_or_else(|e| e.into_inner());
    let style = effective_style(&mut r, &text, &req.style.to_style(), t, canvas);
    let color = resolve_color(&style, theme_color);
    let frame = text_frame(t, canvas);
    let out = render_text(&mut r, &TextDraw { text: &text, style: &style, color, width: frame.width, canvas_height: canvas.1 });
    let png = encode_png(&out.image).map_err(|e| CommandError::new("texte", format!("Le texte n'a pas pu être dessiné : {e}")))?;
    Ok(TextPreviewDto {
        png: base64::engine::general_purpose::STANDARD.encode(png),
        width: out.image.width,
        height: out.image.height,
        lines: out.layout.lines,
        line_height: out.layout.line_height,
        size: style.size_or_default(),
        color: format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]),
    })
}

/// Polices proposées dans le menu Texte : celles du système et Archivo.
pub fn font_list() -> Vec<String> {
    shared_text_renderer().lock().unwrap_or_else(|e| e.into_inner()).font_families()
}

/// Migration des anciens calques : un texte ou un compte à rebours sans taille reçoit la plus grande taille, au plus
/// égale à la hauteur de son cadre, pour laquelle son texte tient sur une ligne dans sa largeur (ce que l'on voyait à
/// l'antenne). Vrai si quelque chose a changé.
pub fn migrate_sizes(scenes: &mut [Scene], canvas: (u32, u32)) -> bool {
    let mut changed = false;
    let mut renderer = None;
    for scene in scenes.iter_mut() {
        for item in scene.items.iter_mut() {
            let (text, style) = match &mut item.kind {
                ItemKind::Text(t) => (t.text.clone(), &mut t.style),
                ItemKind::Countdown(c) => (c.display(None, std::time::SystemTime::UNIX_EPOCH), &mut c.style),
                _ => continue,
            };
            if style.size.is_some() {
                continue;
            }
            let r = renderer.get_or_insert_with(|| shared_text_renderer().lock().unwrap_or_else(|e| e.into_inner()));
            *style = effective_style(r, &text, style, item.transform, canvas);
            changed = true;
        }
    }
    changed
}
