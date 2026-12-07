//! Images du tchat : décodage et encodage PNG, réserve des emotes et des badges.

use std::collections::HashMap;
use std::sync::Arc;

/// Image RGBA 8 bits, alpha non prémultiplié.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Plus grande image acceptée au décodage (côté, en pixels) : une emote ou un badge de Twitch en fait au plus 112.
pub const MAX_IMAGE_SIDE: u32 = 1024;

/// Décode un PNG (tous les types de couleur usuels, profondeur 16 bits ramenée à 8) en RGBA.
pub fn decode_png(bytes: &[u8]) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (w, h) = {
        let i = reader.info();
        (i.width, i.height)
    };
    if w == 0 || h == 0 || w > MAX_IMAGE_SIDE || h > MAX_IMAGE_SIDE {
        return Err(format!("taille d'image refusée : {w} x {h}"));
    }
    let mut buf = vec![0u8; reader.output_buffer_size().ok_or("taille de tampon inconnue")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let px = (info.width * info.height) as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("PNG indexé non étendu".into()),
    };
    if rgba.len() != px * 4 {
        return Err("données d'image incomplètes".into());
    }
    Ok(Image { width: info.width, height: info.height, rgba })
}

/// Encode une image RGBA en PNG.
pub fn encode_png(img: &Image) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width.max(1), img.height.max(1));
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        if img.width == 0 || img.height == 0 {
            w.write_image_data(&[0, 0, 0, 0]).map_err(|e| e.to_string())?;
        } else {
            w.write_image_data(&img.rgba).map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}

/// Images déjà décodées : emotes par identifiant, badges par `"<set_id>/<id>"`.
#[derive(Debug, Clone, Default)]
pub struct ImageStore {
    emotes: HashMap<String, Arc<Image>>,
    badges: HashMap<String, Arc<Image>>,
}

impl ImageStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_emote(&mut self, id: &str, img: Arc<Image>) {
        self.emotes.insert(id.to_string(), img);
    }

    pub fn insert_badge(&mut self, key: &str, img: Arc<Image>) {
        self.badges.insert(key.to_string(), img);
    }

    pub fn emote(&self, id: &str) -> Option<&Arc<Image>> {
        self.emotes.get(id)
    }

    pub fn badge(&self, key: &str) -> Option<&Arc<Image>> {
        self.badges.get(key)
    }
}
