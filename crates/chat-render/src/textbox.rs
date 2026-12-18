//! Mise en page et dessin des calques Texte et Compte à rebours : le même moteur (cosmic-text et tiny-skia, polices
//! Archivo embarquées plus polices du système) dessine le texte à l'antenne et dans la vue Plan.
//!
//! Entrée : texte, style, largeur du cadre en pixels du canevas. Sortie : image RGBA à la taille exacte du cadre
//! (largeur donnée, hauteur = nombre de lignes x hauteur de ligne), jamais mise à l'échelle ensuite.
//!
//! - La largeur du cadre fixe les retours à la ligne ; la taille des caractères ne change jamais.
//! - Un mot plus long que la largeur est coupé à la lettre ; les retours à la ligne saisis sont respectés.
//! - Le souligné est dessiné par le moteur sous chaque ligne, à la position et à l'épaisseur que donne la police.
//! - Une police absente se replie sur Archivo.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use cosmic_text::{fontdb, Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, SwashCache, UnderlineStyle, Weight, Wrap};
use studio_core::text_style::{TextAlign, TextStyle, FALLBACK_FONT, MAX_SIZE, MIN_SIZE, REFERENCE_HEIGHT};

use crate::image::Image;
use crate::render::{blend_rect, embedded_source, unpremultiply, REGULAR_TTF, SEMIBOLD_TTF};

/// Débord à droite d'une ligne en italique, en multiple de la taille des caractères.
const ITALIC_OVERHANG: f32 = 0.12;

/// Hauteur de ligne, en multiple de la taille des caractères.
pub const LINE_HEIGHT_RATIO: f32 = 1.2;

/// Une demande de dessin.
#[derive(Debug, Clone, Copy)]
pub struct TextRequest<'a> {
    pub text: &'a str,
    pub style: &'a TextStyle,
    /// Largeur du cadre, en pixels du canevas.
    pub width: u32,
    /// Hauteur du canevas de la vidéo : la taille du style est donnée pour 1080 px et suit cette hauteur.
    pub canvas_height: u32,
    pub color: [u8; 3],
}

/// Mise en page : nombre de lignes, hauteur de ligne et hauteur totale du cadre, en pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLayout {
    pub lines: usize,
    pub line_height: u32,
    pub height: u32,
    /// Taille des caractères en pixels du canevas (jamais changée par la largeur du cadre).
    pub font_px: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextRender {
    pub image: Image,
    pub layout: TextLayout,
}

pub struct TextRenderer {
    fonts: FontSystem,
    swash: SwashCache,
    /// Familles connues, en minuscules vers leur nom exact.
    families: BTreeMap<String, String>,
}

impl Default for TextRenderer {
    fn default() -> Self {
        Self::new()
    }
}

fn collect_families(fonts: &FontSystem) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for face in fonts.db().faces() {
        for (name, _) in &face.families {
            out.entry(name.to_lowercase()).or_insert_with(|| name.clone());
        }
    }
    out
}

/// Texte nettoyé : fins de ligne unifiées, tabulations en espaces, autres caractères de contrôle retirés.
fn clean(text: &str) -> String {
    let unified = text.replace("\r\n", "\n").replace('\r', "\n");
    unified
        .chars()
        .filter_map(|c| match c {
            '\n' => Some('\n'),
            '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

impl TextRenderer {
    /// Archivo embarquée plus les polices du système (lent au premier appel : à garder pour toute la session).
    pub fn new() -> Self {
        let fonts = FontSystem::new_with_fonts([embedded_source(REGULAR_TTF), embedded_source(SEMIBOLD_TTF)]);
        let families = collect_families(&fonts);
        Self { fonts, swash: SwashCache::new(), families }
    }

    /// Archivo seule, sans police du système : rendu identique d'une machine à l'autre (tests).
    pub fn with_embedded_fonts_only() -> Self {
        let mut db = fontdb::Database::new();
        db.load_font_source(embedded_source(REGULAR_TTF));
        db.load_font_source(embedded_source(SEMIBOLD_TTF));
        let fonts = FontSystem::new_with_locale_and_db("fr-FR".to_string(), db);
        let families = collect_families(&fonts);
        Self { fonts, swash: SwashCache::new(), families }
    }

    /// Polices proposées : celles du système et Archivo, triées sans tenir compte de la casse, sans doublon.
    pub fn font_families(&self) -> Vec<String> {
        let mut names: Vec<String> = self.families.values().filter(|n| !n.trim().is_empty()).cloned().collect();
        if !names.iter().any(|n| n == FALLBACK_FONT) {
            names.push(FALLBACK_FONT.to_string());
        }
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        names
    }

    /// Nom de famille à utiliser : celui demandé s'il existe, sinon Archivo (dont le gras est sa graisse 600).
    fn family(&self, font: &str) -> String {
        self.families.get(&font.trim().to_lowercase()).cloned().unwrap_or_else(|| FALLBACK_FONT.to_string())
    }

    /// Graisse exacte d'une face de la famille, la plus proche de 400 (normal) ou de 700 (gras) en préférant, à
    /// distance égale, la plus lourde pour le gras. cosmic-text ne retient comme police principale qu'une face dont la
    /// graisse est exactement celle demandée : demander 700 à une famille qui n'a que du 600 (Archivo) ferait
    /// retomber sur une autre police du système.
    fn weight(&self, family: &str, bold: bool, italic: bool) -> Weight {
        let target: i32 = if bold { 700 } else { 400 };
        let wanted = family.to_lowercase();
        let best = self
            .fonts
            .db()
            .faces()
            .filter(|f| f.families.iter().any(|(n, _)| n.to_lowercase() == wanted))
            .map(|f| {
                let is_italic = f.style != fontdb::Style::Normal;
                let w = i32::from(f.weight.0);
                // Le style demandé d'abord, puis la graisse la plus proche.
                ((is_italic != italic) as i32, (w - target).abs(), if bold { -w } else { w }, f.weight.0)
            })
            .min();
        best.map_or(if bold { Weight::BOLD } else { Weight::NORMAL }, |(_, _, _, w)| Weight(w))
    }

    fn metrics(style: &TextStyle, canvas_height: u32) -> (f32, u32) {
        let k = canvas_height.max(1) as f32 / REFERENCE_HEIGHT as f32;
        let font_px = (style.size_or_default() as f32 * k).max(1.0);
        (font_px, ((font_px * LINE_HEIGHT_RATIO).round() as u32).max(1))
    }

    fn buffer(&mut self, req: &TextRequest<'_>, wrap_width: Option<f32>) -> (Buffer, TextLayout) {
        let (font_px, line_height) = Self::metrics(req.style, req.canvas_height);
        let family = self.family(&req.style.font);
        let mut attrs = Attrs::new()
            .family(Family::Name(&family))
            .weight(self.weight(&family, req.style.bold, req.style.italic))
            .style(if req.style.italic { Style::Italic } else { Style::Normal });
        if req.style.underline {
            attrs = attrs.underline(UnderlineStyle::Single);
        }
        let align = match req.style.align {
            TextAlign::Left => Align::Left,
            TextAlign::Center => Align::Center,
            TextAlign::Right => Align::Right,
        };
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(font_px, line_height as f32));
        // L'italique dépasse à droite de la dernière lettre d'une ligne : on réserve ce débord pour qu'il ne soit pas coupé.
        let wrap_width = wrap_width.map(|w| {
            let debord = if req.style.italic { (font_px * ITALIC_OVERHANG).ceil() } else { 0.0 };
            if w > debord * 4.0 {
                w - debord
            } else {
                w
            }
        });
        buf.set_wrap(if wrap_width.is_some() { Wrap::WordOrGlyph } else { Wrap::None });
        buf.set_size(wrap_width, None);
        buf.set_text(&clean(req.text), &attrs, Shaping::Advanced, Some(align));
        buf.shape_until_scroll(&mut self.fonts, false);
        let lines = buf.layout_runs().count().max(1);
        (buf, TextLayout { lines, line_height, height: lines as u32 * line_height, font_px })
    }

    /// Mise en page seule (sans dessiner) : nombre de lignes et hauteur du cadre.
    pub fn layout(&mut self, req: &TextRequest<'_>) -> TextLayout {
        self.buffer(req, Some(req.width.max(1) as f32)).1
    }

    /// Largeur du texte sur une seule ligne (retours à la ligne saisis exceptés : la plus large des lignes), en pixels
    /// du canevas.
    pub fn natural_width(&mut self, text: &str, style: &TextStyle, canvas_height: u32) -> f32 {
        let req = TextRequest { text, style, width: 1, canvas_height, color: [0; 3] };
        let (buf, _) = self.buffer(&req, None);
        buf.layout_runs().map(|r| r.line_w).fold(0.0f32, f32::max)
    }

    /// Taille de migration d'un ancien calque : la plus grande taille (pixels d'un canevas de 1080 px de haut) dont la
    /// ligne (taille x `LINE_HEIGHT_RATIO`) tient dans la hauteur du cadre et pour laquelle le texte tient sur une ligne
    /// dans la largeur du cadre. L'image du texte n'est ainsi jamais plus haute que l'ancien cadre. `MIN_SIZE` si rien
    /// ne tient.
    pub fn fit_size(&mut self, text: &str, style: &TextStyle, box_w: u32, box_h: u32, canvas_height: u32) -> u32 {
        let k = REFERENCE_HEIGHT as f32 / canvas_height.max(1) as f32;
        let high = ((box_h as f32 * k / LINE_HEIGHT_RATIO).floor() as u32).clamp(MIN_SIZE, MAX_SIZE);
        let fits = |this: &mut Self, size: u32| {
            let s = TextStyle { size: Some(size), ..style.clone() };
            this.natural_width(text, &s, canvas_height) <= box_w as f32
        };
        if fits(self, high) {
            return high;
        }
        let (mut lo, mut hi) = (MIN_SIZE, high);
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if fits(self, mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// Dessine le texte : image RGBA (alpha non prémultiplié) de `width` x `layout.height` pixels.
    pub fn render(&mut self, req: &TextRequest<'_>) -> TextRender {
        let width = req.width.max(1);
        let (mut buf, layout) = self.buffer(req, Some(width as f32));
        let (w, h) = (width as i32, layout.height as i32);
        let mut data = vec![0u8; width as usize * layout.height as usize * 4];
        let color = Color::rgb(req.color[0], req.color[1], req.color[2]);
        buf.draw(&mut self.fonts, &mut self.swash, color, |gx, gy, gw, gh, c| {
            blend_rect(&mut data, w, h, gx, gy, gw, gh, c);
        });
        TextRender { image: Image { width, height: layout.height, rgba: unpremultiply(&data) }, layout }
    }
}

/// Moteur de texte unique de l'application : le moteur de diffusion et la vue Plan dessinent avec le même.
pub fn shared_text_renderer() -> &'static Mutex<TextRenderer> {
    static SHARED: OnceLock<Mutex<TextRenderer>> = OnceLock::new();
    SHARED.get_or_init(|| Mutex::new(TextRenderer::new()))
}
