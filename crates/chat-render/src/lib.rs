//! Rendu du tchat en image transparente (Rust pur, sans Windows).
//!
//! Entrée : taille du panneau en pixels, derniers messages, images déjà décodées. Sortie : image RGBA à la taille
//! exacte du panneau, jamais mise à l'échelle ensuite (donc nette). Les valeurs de la conception valent pour un
//! canevas de 1080 px de haut et suivent la hauteur du canevas : texte 26 px, interligne 36 px, emotes 32 px,
//! badges 22 px, marge 16 px, fondu du haut 48 px, rayon 16 px.
//!
//! Les polices Archivo (Regular et SemiBold, licence OFL, voir `fonts/OFL.txt`) sont embarquées ; les autres
//! écritures et les emoji passent par les polices du système (repli de cosmic-text).

mod color;
mod image;
mod render;
mod textbox;

pub use color::{contrast, luminance, name_color, palette_color, parse_hex, readable, MIN_CONTRAST, PANEL_ALPHA, PANEL_RGB, TEXT_RGB};
pub use image::{decode_png, encode_png, Image, ImageStore, MAX_IMAGE_SIDE};
pub use render::{ChatRenderer, EmoteRect, RenderRequest, Style, MAX_ANIMATED, MAX_MESSAGE_CHARS};
pub use textbox::{shared_text_renderer, TextLayout, TextRender, TextRenderer, TextRequest, LINE_HEIGHT_RATIO};
