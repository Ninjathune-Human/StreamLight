//! Tchat à l'antenne côté application : garde les derniers messages, applique les retraits de la modération et
//! décide quand redessiner le panneau (4 fois par seconde au plus, jamais masqué), dans deux fichiers PNG alternés.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use studio_chat_render::{encode_png, ChatRenderer, RenderRequest};
use studio_core::chat::{ChatMessage, ChatRemoval, Fragment};
use studio_core::scene::Transform;
use studio_engine::chat_layer::ChatEmoteSlot;
use studio_engine::StreamEngine;

use crate::chat_gifs::GifCache;
use crate::chat_images::ImageCache;

/// Cadence maximale des rendus.
pub const MAX_RENDERS_PER_SECOND: u32 = 4;
/// Nombre de messages gardés (le panneau n'en montre que ce qui tient).
pub const MAX_MESSAGES: usize = 15;

/// Mode du tchat : emotes animées par-dessus le panneau, ou emotes fixes peintes dans le panneau (économe).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatMode {
    Animated,
    Economy,
}

/// Un panneau rendu, prêt pour le moteur : fichier PNG, taille, et emotes animées à poser par-dessus (rectangles
/// en pixels du panneau).
#[derive(Debug, Clone)]
pub struct RenderedPanel {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub emotes: Vec<ChatEmoteSlot>,
}

/// Donne le panneau au moteur sans jamais laisser une emote manquante : quand des GIF apparaissent, ils sont posés
/// AVANT le panneau troué (ils recouvrent d'abord les emotes fixes de l'ancienne image) ; quand ils disparaissent,
/// le panneau qui les peint est posé AVANT leur retrait.
pub fn apply_to_engine(engine: &mut dyn StreamEngine, panel: RenderedPanel) {
    if panel.emotes.is_empty() {
        engine.set_chat_image(panel.path, panel.width, panel.height);
        engine.set_chat_emotes(Vec::new());
    } else {
        engine.set_chat_emotes(panel.emotes);
        engine.set_chat_image(panel.path, panel.width, panel.height);
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct State {
    mode: ChatMode,
    messages: VecDeque<ChatMessage>,
    shown: bool,
    rect: Transform,
    dirty: bool,
    last_render: Option<Instant>,
    /// Taille du dernier rendu, en pixels du canevas.
    last_size: Option<(u32, u32)>,
    /// Taille du texte, en pour cent (100 par défaut).
    text_scale: u32,
    /// Prochain fichier : `false` pour `tchat-a.png`, `true` pour `tchat-b.png`.
    next_b: bool,
}

pub struct ChatOverlay {
    cache: Arc<ImageCache>,
    gifs: Option<Arc<GifCache>>,
    dir: PathBuf,
    canvas: Mutex<(u32, u32)>,
    renderer: Mutex<ChatRenderer>,
    state: Mutex<State>,
}

impl ChatOverlay {
    pub fn new(cache: Arc<ImageCache>, dir: PathBuf, canvas: (u32, u32)) -> Self {
        Self {
            cache,
            gifs: None,
            dir,
            canvas: Mutex::new(canvas),
            renderer: Mutex::new(ChatRenderer::new()),
            state: Mutex::new(State {
                mode: ChatMode::Animated,
                messages: VecDeque::new(),
                shown: false,
                rect: default_rect(),
                dirty: false,
                last_render: None,
                last_size: None,
                text_scale: studio_core::chat::TEXT_SCALE_DEFAULT,
                next_b: false,
            }),
        }
    }

    /// Nouvelle taille du canevas (changement de format de sortie) : le panneau est redessiné à la bonne taille.
    pub fn set_canvas(&self, canvas: (u32, u32)) {
        *lock(&self.canvas) = canvas;
        lock(&self.state).dirty = true;
    }

    /// Taille du texte (pour cent, bornée de 75 à 200 par pas de 5) : un rendu est nécessaire si elle change.
    pub fn set_text_scale(&self, percent: u32) {
        let percent = studio_core::chat::clamp_text_scale(f64::from(percent)).unwrap_or(studio_core::chat::TEXT_SCALE_DEFAULT);
        let mut s = lock(&self.state);
        if s.text_scale != percent {
            s.text_scale = percent;
            s.dirty = true;
        }
    }

    pub fn text_scale(&self) -> u32 {
        lock(&self.state).text_scale
    }

    /// Active les emotes animées : sans cache de GIF, tout reste peint (mode économe de fait).
    pub fn with_gifs(mut self, gifs: Arc<GifCache>) -> Self {
        self.gifs = Some(gifs);
        self
    }

    pub fn mode(&self) -> ChatMode {
        lock(&self.state).mode
    }

    /// Change de mode : un rendu est nécessaire pour peindre ou laisser libres les emotes.
    pub fn set_mode(&self, mode: ChatMode) {
        let mut s = lock(&self.state);
        if s.mode != mode {
            s.mode = mode;
            s.dirty = true;
        }
    }

    /// Adresses des badges du catalogue de Twitch (clés `"<set_id>/<id>"`).
    pub fn set_badge_urls(&self, urls: std::collections::HashMap<String, String>) {
        self.cache.set_badge_urls(urls);
    }

    /// Nouveau message : il sera dessiné au prochain rendu.
    pub fn push(&self, message: ChatMessage) {
        let mut s = lock(&self.state);
        if s.messages.iter().any(|m| m.id == message.id) {
            return;
        }
        s.messages.push_back(message);
        while s.messages.len() > MAX_MESSAGES {
            s.messages.pop_front();
        }
        s.dirty = true;
    }

    /// Retrait demandé par la modération de Twitch.
    pub fn remove(&self, removal: &ChatRemoval) {
        let mut s = lock(&self.state);
        let before = s.messages.len();
        match removal {
            ChatRemoval::Message { message_id } => s.messages.retain(|m| &m.id != message_id),
            ChatRemoval::User { user_id } => s.messages.retain(|m| &m.user_id != user_id),
            ChatRemoval::All => s.messages.clear(),
        }
        if s.messages.len() != before {
            s.dirty = true;
        }
    }

    /// Vrai quand un rendu attend (panneau affiché et contenu changé).
    pub fn pending(&self) -> bool {
        let s = lock(&self.state);
        s.shown && s.dirty
    }

    pub fn len(&self) -> usize {
        lock(&self.state).messages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn contains(&self, message_id: &str) -> bool {
        lock(&self.state).messages.iter().any(|m| m.id == message_id)
    }

    /// Affichage et boîte (fractions du cadre). Un rendu est nécessaire quand le panneau devient visible ou quand
    /// sa taille en pixels change ; un simple déplacement ne redessine rien.
    pub fn set_layer(&self, shown: bool, rect: Transform) {
        let mut s = lock(&self.state);
        let size = Self::pixels(*lock(&self.canvas), rect);
        if (shown && !s.shown) || (shown && s.last_size != Some(size)) {
            s.dirty = true;
        }
        s.shown = shown;
        s.rect = rect;
    }

    fn pixels(canvas: (u32, u32), rect: Transform) -> (u32, u32) {
        let w = (rect.w * canvas.0 as f32).round().max(1.0) as u32;
        let h = (rect.h * canvas.1 as f32).round().max(1.0) as u32;
        (w, h)
    }

    /// Redessine le panneau si c'est nécessaire et permis à l'instant `now`, puis appelle `apply(fichier, largeur,
    /// hauteur)`. Les images manquantes sont téléchargées d'abord (échec : repli sans image).
    pub async fn render_if_due(&self, now: Instant, apply: impl FnOnce(RenderedPanel)) {
        let (messages, size, file_b, mode, scale) = {
            let s = lock(&self.state);
            if !s.shown || !s.dirty {
                return;
            }
            let gap = Duration::from_millis(1000 / u64::from(MAX_RENDERS_PER_SECOND));
            if s.last_render.is_some_and(|t| now.saturating_duration_since(t) < gap) {
                return;
            }
            (s.messages.iter().cloned().collect::<Vec<_>>(), Self::pixels(*lock(&self.canvas), s.rect), s.next_b, s.mode, s.text_scale)
        };
        let images = self.cache.prepare(&messages).await;
        // Mode animé : les GIF des emotes qui en ont un, téléchargés une fois ; sans GIF, l'emote reste peinte.
        let mut gif_paths = std::collections::HashMap::new();
        if let (ChatMode::Animated, Some(gifs)) = (mode, &self.gifs) {
            let mut ids: Vec<String> = Vec::new();
            for m in messages.iter().rev() {
                for f in &m.fragments {
                    if let Fragment::Emote { id, animated: true, .. } = f {
                        if images.emote(id).is_some() && !ids.contains(id) {
                            ids.push(id.clone());
                        }
                    }
                }
            }
            gif_paths = gifs.prepare(&ids).await;
        }
        let allowed: std::collections::HashSet<String> = gif_paths.keys().cloned().collect();
        let request = RenderRequest {
            width: size.0,
            height: size.1,
            canvas_height: lock(&self.canvas).1,
            messages: &messages,
            images: &images,
        };
        let (image, holes) = {
            let mut r = lock(&self.renderer);
            r.set_text_scale(scale);
            if allowed.is_empty() {
                (r.render(&request), Vec::new())
            } else {
                r.render_hybrid(&request, &allowed)
            }
        };
        let emotes: Vec<ChatEmoteSlot> = holes
            .into_iter()
            .filter_map(|h| {
                gif_paths.get(&h.id).map(|path| ChatEmoteSlot { path: path.clone(), x: h.x, y: h.y, width: h.width, height: h.height })
            })
            .collect();
        let Ok(bytes) = encode_png(&image) else { return };
        if std::fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let path = self.dir.join(if file_b { "tchat-b.png" } else { "tchat-a.png" });
        if std::fs::write(&path, bytes).is_err() {
            return;
        }
        {
            let mut s = lock(&self.state);
            s.dirty = false;
            s.last_render = Some(now);
            s.last_size = Some(size);
            s.next_b = !file_b;
        }
        apply(RenderedPanel { path, width: size.0, height: size.1, emotes });
    }
}

/// Boîte par défaut, commune à toutes les scènes : x 2 %, y 52 %, largeur 26 %, hauteur 44 %.
pub fn default_rect() -> Transform {
    Transform { x: 0.02, y: 0.52, w: 0.26, h: 0.44 }
}
