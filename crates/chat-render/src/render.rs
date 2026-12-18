use std::sync::Arc;

use cosmic_text::{fontdb, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use studio_core::chat::{clamp_text_scale, ChatMessage, Fragment, TEXT_SCALE_DEFAULT};
use tiny_skia::{FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Transform};

use crate::color::{name_color, PANEL_ALPHA, PANEL_RGB, TEXT_RGB};
use crate::image::{Image, ImageStore};

pub(crate) const REGULAR_TTF: &[u8] = include_bytes!("../fonts/Archivo-Regular.ttf");
pub(crate) const SEMIBOLD_TTF: &[u8] = include_bytes!("../fonts/Archivo-SemiBold.ttf");

/// Longueur maximale d'un message dessiné, en caractères (le maximum de Twitch est 500).
pub const MAX_MESSAGE_CHARS: usize = 500;
/// Emotes animées affichées à la fois au plus (les plus récentes) ; les autres restent peintes fixes.
pub const MAX_ANIMATED: usize = 16;
/// Hauteur du canevas pour laquelle les valeurs de la conception sont données.
const REFERENCE_HEIGHT: f32 = 1080.0;

/// Valeurs de mise en page, en pixels du canevas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub text: f32,
    pub line: f32,
    pub emote: f32,
    pub badge: f32,
    pub pad: f32,
    pub fade: f32,
    pub radius: f32,
}

impl Style {
    /// Valeurs de la conception à 1080 px, proportionnelles à la hauteur du canevas (bornée de 1/4 à 4 fois).
    pub fn for_canvas_height(canvas_height: u32) -> Style {
        let k = (canvas_height as f32 / REFERENCE_HEIGHT).clamp(0.25, 4.0);
        Style { text: 26.0 * k, line: 36.0 * k, emote: 32.0 * k, badge: 22.0 * k, pad: 16.0 * k, fade: 48.0 * k, radius: 16.0 * k }
    }

    /// Taille du texte réglée par l'utilisateur (`percent`, 100 = inchangé) : multiplie le texte, l'interligne, les
    /// emotes et les badges, et eux seuls ; la marge, le fondu et le rayon restent ceux du canevas.
    pub fn scaled(self, percent: u32) -> Style {
        let f = percent as f32 / 100.0;
        Style { text: self.text * f, line: self.line * f, emote: self.emote * f, badge: self.badge * f, ..self }
    }
}

/// Rectangle d'une emote dans le panneau, en pixels (origine en haut à gauche du panneau), avec son identifiant Twitch.
/// Sert à poser autre chose que l'image fixe sur l'emote (emotes animées).
#[derive(Debug, Clone, PartialEq)]
pub struct EmoteRect {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Une demande de rendu.
pub struct RenderRequest<'a> {
    /// Taille exacte du panneau, en pixels.
    pub width: u32,
    pub height: u32,
    /// Hauteur du canevas de la vidéo, qui règle l'échelle des valeurs.
    pub canvas_height: u32,
    /// Les derniers messages, du plus ancien au plus récent.
    pub messages: &'a [ChatMessage],
    pub images: &'a ImageStore,
}

enum Part {
    Text { buf: Buffer, color: Color },
    Image { img: Arc<Image>, w: f32, h: f32, emote: Option<String> },
}

/// Emotes animées du rendu hybride : identifiants permis (`None` : tout est peint) et trous laissés.
struct Anim<'a> {
    ids: Option<&'a std::collections::HashSet<String>>,
    holes: Vec<EmoteRect>,
}

struct Chunk {
    parts: Vec<(f32, Part)>,
    width: f32,
}

struct Line {
    items: Vec<(f32, Part)>,
}

pub struct ChatRenderer {
    fonts: FontSystem,
    swash: SwashCache,
    /// Taille du texte en pour cent (100 par défaut).
    text_scale: u32,
}

impl Default for ChatRenderer {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn embedded_source(data: &'static [u8]) -> fontdb::Source {
    fontdb::Source::Binary(Arc::new(data))
}

impl ChatRenderer {
    /// Archivo embarquée plus les polices du système (lent au premier appel : à garder pour toute la session).
    pub fn new() -> Self {
        let fonts = FontSystem::new_with_fonts([embedded_source(REGULAR_TTF), embedded_source(SEMIBOLD_TTF)]);
        Self { fonts, swash: SwashCache::new(), text_scale: TEXT_SCALE_DEFAULT }
    }

    /// Archivo seule, sans police du système : rendu identique d'une machine à l'autre (tests).
    pub fn with_embedded_fonts_only() -> Self {
        let mut db = fontdb::Database::new();
        db.load_font_source(embedded_source(REGULAR_TTF));
        db.load_font_source(embedded_source(SEMIBOLD_TTF));
        let fonts = FontSystem::new_with_locale_and_db("fr-FR".to_string(), db);
        Self { fonts, swash: SwashCache::new(), text_scale: TEXT_SCALE_DEFAULT }
    }

    /// Taille du texte en pour cent, de 75 à 200 par pas de 5 (une autre valeur est ramenée) ; s'applique aux
    /// rendus suivants, les deux modes (emotes animées ou peintes) compris.
    pub fn set_text_scale(&mut self, percent: u32) {
        self.text_scale = clamp_text_scale(f64::from(percent)).unwrap_or(TEXT_SCALE_DEFAULT);
    }

    pub fn text_scale(&self) -> u32 {
        self.text_scale
    }

    fn attrs(bold: bool) -> Attrs<'static> {
        if bold {
            Attrs::new().family(Family::Name("Archivo SemiBold")).weight(Weight::SEMIBOLD)
        } else {
            Attrs::new().family(Family::Name("Archivo")).weight(Weight::NORMAL)
        }
    }

    fn shape(&mut self, text: &str, bold: bool, st: &Style) -> (Buffer, f32) {
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(st.text.max(1.0), st.line.max(1.0)));
        buf.set_wrap(Wrap::None);
        buf.set_size(None, None);
        buf.set_text(text, &Self::attrs(bold), Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fonts, false);
        let w = buf.layout_runs().map(|r| r.line_w).fold(0.0f32, f32::max);
        (buf, w)
    }

    fn text_chunk(&mut self, text: &str, bold: bool, color: Color, st: &Style) -> Chunk {
        let (buf, w) = self.shape(text, bold, st);
        Chunk { parts: vec![(0.0, Part::Text { buf, color })], width: w }
    }

    /// Coupe un mot plus large que la ligne en morceaux qui tiennent.
    fn split_word(&mut self, word: &str, bold: bool, color: Color, avail: f32, st: &Style) -> Vec<Chunk> {
        let chars: Vec<char> = word.chars().collect();
        let mut out = Vec::new();
        let mut start = 0usize;
        while start < chars.len() {
            let rest: String = chars[start..].iter().collect();
            let (_, full) = self.shape(&rest, bold, st);
            if full <= avail || chars.len() - start == 1 {
                out.push(self.text_chunk(&rest, bold, color, st));
                break;
            }
            let n_all = chars.len() - start;
            let mut n = (((n_all as f32) * avail / full).floor() as usize).clamp(1, n_all);
            for _ in 0..64 {
                let s: String = chars[start..start + n].iter().collect();
                let (_, w) = self.shape(&s, bold, st);
                if w <= avail || n == 1 {
                    break;
                }
                n -= 1;
            }
            let s: String = chars[start..start + n].iter().collect();
            out.push(self.text_chunk(&s, bold, color, st));
            start += n;
        }
        out
    }

    fn image_part(img: &Arc<Image>, target_h: f32, emote: Option<String>) -> (f32, Part) {
        let ratio = if img.height == 0 { 1.0 } else { img.width as f32 / img.height as f32 };
        let w = (target_h * ratio).clamp(1.0, target_h * 4.0);
        (w, Part::Image { img: img.clone(), w, h: target_h, emote })
    }

    /// Chaîne de morceaux insécables d'un message, avec la largeur d'une espace entre eux.
    fn chunks_of(&mut self, msg: &ChatMessage, images: &ImageStore, avail: f32, st: &Style) -> Vec<Chunk> {
        let text_color = Color::rgb(TEXT_RGB[0], TEXT_RGB[1], TEXT_RGB[2]);
        let nick_rgb = name_color(msg.color.as_deref(), &msg.user_id);
        let nick_color = Color::rgb(nick_rgb[0], nick_rgb[1], nick_rgb[2]);
        let mut chunks: Vec<Chunk> = Vec::new();

        // Premier morceau : badges, pseudo en gras dans sa couleur, deux-points (jamais séparés).
        let mut head = Chunk { parts: Vec::new(), width: 0.0 };
        let gap = st.badge * 0.2;
        for b in &msg.badges {
            if let Some(img) = images.badge(&format!("{}/{}", b.set_id, b.id)) {
                let (w, part) = Self::image_part(img, st.badge, None);
                head.parts.push((head.width, part));
                head.width += w + gap;
            }
        }
        let name = clean(if msg.display_name.trim().is_empty() { &msg.login } else { &msg.display_name }, 60);
        let (nbuf, nw) = self.shape(&name, true, st);
        head.parts.push((head.width, Part::Text { buf: nbuf, color: nick_color }));
        head.width += nw;
        let (cbuf, cw) = self.shape(":", false, st);
        head.parts.push((head.width, Part::Text { buf: cbuf, color: text_color }));
        head.width += cw;
        // Un pseudo plus large que la ligne est coupé comme un mot.
        if head.width > avail {
            let mut cut = self.split_word(&format!("{name}:"), true, nick_color, avail, st);
            chunks.append(&mut cut);
        } else {
            chunks.push(head);
        }

        let mut budget = MAX_MESSAGE_CHARS;
        let frags: Vec<Fragment> = if msg.fragments.is_empty() { vec![Fragment::Text(msg.text.clone())] } else { msg.fragments.clone() };
        for f in &frags {
            if budget == 0 {
                break;
            }
            match f {
                Fragment::Text(t) => self.words(t, false, text_color, &mut budget, &mut chunks, avail, st),
                Fragment::Mention { text, .. } => self.words(text, true, text_color, &mut budget, &mut chunks, avail, st),
                Fragment::Emote { id, name, .. } => {
                    budget = budget.saturating_sub(name.chars().count().max(1));
                    if let Some(img) = images.emote(id) {
                        let (w, part) = Self::image_part(img, st.emote, Some(id.clone()));
                        chunks.push(Chunk { parts: vec![(0.0, part)], width: w.min(avail.max(1.0)) });
                    } else {
                        // Image indisponible : le nom de l'emote en texte.
                        let n = clean(name, 60);
                        self.words(&n, false, text_color, &mut 60usize.clone(), &mut chunks, avail, st);
                    }
                }
            }
        }
        chunks
    }

    #[allow(clippy::too_many_arguments)]
    fn words(&mut self, text: &str, bold: bool, color: Color, budget: &mut usize, out: &mut Vec<Chunk>, avail: f32, st: &Style) {
        let cleaned = clean(text, *budget);
        *budget = budget.saturating_sub(cleaned.chars().count());
        for word in cleaned.split_whitespace() {
            let (buf, w) = self.shape(word, bold, st);
            if w > avail {
                out.append(&mut self.split_word(word, bold, color, avail, st));
            } else {
                out.push(Chunk { parts: vec![(0.0, Part::Text { buf, color })], width: w });
            }
        }
    }

    fn lay_out(&mut self, chunks: Vec<Chunk>, avail: f32, space: f32) -> Vec<Line> {
        let mut lines: Vec<Line> = vec![Line { items: Vec::new() }];
        let mut x = 0.0f32;
        for ch in chunks {
            let fits = x == 0.0 || x + space + ch.width <= avail;
            if !fits {
                lines.push(Line { items: Vec::new() });
                x = 0.0;
            } else if x > 0.0 {
                x += space;
            }
            for (dx, part) in ch.parts {
                lines.last_mut().expect("une ligne au moins").items.push((x + dx, part));
            }
            x += ch.width;
        }
        lines
    }

    /// Mode hybride : comme `render`, mais les emotes dont l'identifiant est dans `animated` (leur GIF est prêt) ne
    /// sont pas peintes quand elles sont entièrement visibles (sous le fondu du haut) et dans la limite de
    /// `MAX_ANIMATED`, les plus récentes d'abord. Rend l'image et le rectangle de chaque emote laissée libre, dans
    /// l'ordre de lecture : c'est là que le moteur pose le GIF. Une emote sans image fixe n'est jamais animée (son
    /// nom est écrit à la place).
    pub fn render_hybrid(&mut self, req: &RenderRequest<'_>, animated: &std::collections::HashSet<String>) -> (Image, Vec<EmoteRect>) {
        let mut rects = Vec::new();
        let mut anim = Anim { ids: Some(animated), holes: Vec::new() };
        let img = self.render_inner(req, &mut rects, &mut anim);
        let mut holes = anim.holes;
        holes.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap_or(std::cmp::Ordering::Equal));
        (img, holes)
    }

    /// Rend le panneau. Jamais de panique : une boîte vide ou minuscule donne une image vide ou un panneau sans texte.
    pub fn render(&mut self, req: &RenderRequest<'_>) -> Image {
        self.render_with_emotes(req).0
    }

    /// Comme `render`, avec le rectangle de chaque emote dessinée (image disponible et visible dans le panneau),
    /// dans l'ordre de lecture.
    pub fn render_with_emotes(&mut self, req: &RenderRequest<'_>) -> (Image, Vec<EmoteRect>) {
        let mut rects = Vec::new();
        let img = self.render_inner(req, &mut rects, &mut Anim { ids: None, holes: Vec::new() });
        // Ordre de lecture : de haut en bas, puis de gauche à droite.
        rects.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap_or(std::cmp::Ordering::Equal));
        (img, rects)
    }

    fn render_inner(&mut self, req: &RenderRequest<'_>, rects: &mut Vec<EmoteRect>, anim: &mut Anim<'_>) -> Image {
        let (w, h) = (req.width, req.height);
        let empty = Image { width: w, height: h, rgba: vec![0; (w as usize) * (h as usize) * 4] };
        let (Some(mut panel), Some(mut content)) = (Pixmap::new(w.max(1), h.max(1)), Pixmap::new(w.max(1), h.max(1))) else {
            return empty;
        };
        if w == 0 || h == 0 {
            return empty;
        }
        let st = Style::for_canvas_height(req.canvas_height).scaled(self.text_scale);
        fill_rounded(&mut panel, st.radius);

        let avail = w as f32 - 2.0 * st.pad;
        if avail >= 1.0 && (h as f32) > 2.0 * st.pad {
            let (_, space) = self.shape(" ", false, &st);
            let space = if space > 0.0 { space } else { st.text * 0.25 };
            let mut y_bottom = h as f32 - st.pad;
            for msg in req.messages.iter().rev() {
                if y_bottom <= -st.line {
                    break;
                }
                let chunks = self.chunks_of(msg, req.images, avail, &st);
                let lines = self.lay_out(chunks, avail, space);
                let top = y_bottom - lines.len() as f32 * st.line;
                for (i, line) in lines.into_iter().enumerate() {
                    let ly = top + i as f32 * st.line;
                    for (x, part) in line.items {
                        self.draw_part(&mut content, part, st.pad + x, ly, &st, rects, anim);
                    }
                }
                y_bottom = top;
            }
            fade_top(&mut content, st.fade);
        }
        panel.draw_pixmap(0, 0, content.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        Image { width: w, height: h, rgba: unpremultiply(panel.data()) }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_part(&mut self, content: &mut Pixmap, part: Part, x: f32, line_top: f32, st: &Style, rects: &mut Vec<EmoteRect>, anim: &mut Anim<'_>) {
        match part {
            Part::Text { mut buf, color } => {
                let (ox, oy) = (x.round() as i32, line_top.round() as i32);
                let (cw, ch) = (content.width() as i32, content.height() as i32);
                let data = content.data_mut();
                buf.draw(&mut self.fonts, &mut self.swash, color, |gx, gy, gw, gh, c| {
                    blend_rect(data, cw, ch, ox + gx, oy + gy, gw, gh, c);
                });
            }
            Part::Image { img, w, h, emote } => {
                let Some(mut pm) = Pixmap::new(img.width.max(1), img.height.max(1)) else { return };
                for (dst, src) in pm.data_mut().chunks_exact_mut(4).zip(img.rgba.chunks_exact(4)) {
                    let a = src[3] as u32;
                    dst[0] = ((src[0] as u32 * a + 127) / 255) as u8;
                    dst[1] = ((src[1] as u32 * a + 127) / 255) as u8;
                    dst[2] = ((src[2] as u32 * a + 127) / 255) as u8;
                    dst[3] = src[3];
                }
                let (sx, sy) = (w / img.width.max(1) as f32, h / img.height.max(1) as f32);
                // Centrée dans la hauteur de ligne.
                let top = line_top + (st.line - h) / 2.0;
                if let Some(id) = emote {
                    let (cw, ch) = (content.width() as f32, content.height() as f32);
                    // Emote animée entièrement visible, sous le fondu : laissée libre pour le GIF du moteur.
                    let whole = x >= 0.0 && x + w <= cw && top >= st.fade && top + h <= ch;
                    if whole && anim.holes.len() < MAX_ANIMATED && anim.ids.is_some_and(|set| set.contains(&id)) {
                        anim.holes.push(EmoteRect { id, x, y: top, width: w, height: h });
                        return;
                    }
                    if x + w > 0.0 && x < cw && top + h > 0.0 && top < ch {
                        rects.push(EmoteRect { id, x, y: top, width: w, height: h });
                    }
                }
                let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() };
                content.draw_pixmap(0, 0, pm.as_ref(), &paint, Transform::from_row(sx, 0.0, 0.0, sy, x, top), None);
            }
        }
    }
}

/// Retire les caractères de contrôle (les retours à la ligne deviennent des espaces) et borne la longueur.
fn clean(s: &str, max_chars: usize) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(max_chars).collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn blend_rect(data: &mut [u8], cw: i32, ch: i32, x: i32, y: i32, w: u32, h: u32, c: Color) {
    let a = c.a() as u32;
    if a == 0 {
        return;
    }
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + w as i32).min(cw), (y + h as i32).min(ch));
    let (r, g, b) = (c.r() as u32 * a / 255, c.g() as u32 * a / 255, c.b() as u32 * a / 255);
    for py in y0..y1 {
        for px in x0..x1 {
            let i = ((py * cw + px) * 4) as usize;
            let inv = 255 - a;
            data[i] = (r + data[i] as u32 * inv / 255).min(255) as u8;
            data[i + 1] = (g + data[i + 1] as u32 * inv / 255).min(255) as u8;
            data[i + 2] = (b + data[i + 2] as u32 * inv / 255).min(255) as u8;
            data[i + 3] = (a + data[i + 3] as u32 * inv / 255).min(255) as u8;
        }
    }
}

/// Fondu du haut : l'opacité du contenu passe de 0 (bord) à 1 (à `fade` pixels).
fn fade_top(content: &mut Pixmap, fade: f32) {
    if fade <= 0.0 {
        return;
    }
    let w = content.width() as usize;
    let rows = (fade.ceil() as usize).min(content.height() as usize);
    let data = content.data_mut();
    for y in 0..rows {
        let f = ((y as f32 + 0.5) / fade).clamp(0.0, 1.0);
        for px in data[y * w * 4..(y + 1) * w * 4].iter_mut() {
            *px = (*px as f32 * f).round() as u8;
        }
    }
}

fn fill_rounded(pm: &mut Pixmap, radius: f32) {
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    let r = radius.clamp(0.0, w.min(h) / 2.0);
    let k = 0.552_284_75 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(r, 0.0);
    pb.line_to(w - r, 0.0);
    pb.cubic_to(w - r + k, 0.0, w, r - k, w, r);
    pb.line_to(w, h - r);
    pb.cubic_to(w, h - r + k, w - r + k, h, w - r, h);
    pb.line_to(r, h);
    pb.cubic_to(r - k, h, 0.0, h - r + k, 0.0, h - r);
    pb.line_to(0.0, r);
    pb.cubic_to(0.0, r - k, r - k, 0.0, r, 0.0);
    pb.close();
    let Some(path) = pb.finish() else { return };
    let mut paint = Paint::default();
    paint.set_color_rgba8(PANEL_RGB[0], PANEL_RGB[1], PANEL_RGB[2], PANEL_ALPHA);
    paint.anti_alias = true;
    pm.fill_path(&path, &paint, tiny_skia::FillRule::Winding, Transform::identity(), None);
}

pub(crate) fn unpremultiply(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for px in data.chunks_exact(4) {
        let a = px[3] as u32;
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let un = |c: u8| ((c as u32 * 255 + a / 2) / a).min(255) as u8;
            out.extend_from_slice(&[un(px[0]), un(px[1]), un(px[2]), px[3]]);
        }
    }
    out
}
