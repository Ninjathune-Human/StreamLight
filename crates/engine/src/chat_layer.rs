//! Calque du tchat à l'antenne : état (affiché ou non, boîte) et animation latérale de 300 ms.
//!
//! Seule la position de l'élément bouge : l'image du panneau n'est pas redessinée pendant le glissement. Le panneau
//! entre depuis le bord latéral le plus proche (gauche si le centre du panneau est dans la moitié gauche), avec une
//! décélération, et ressort de la même façon au masquage avant de devenir invisible. Logique pure, sans libobs.

use std::time::{Duration, Instant};

use studio_core::scene::Transform;

/// Durée du glissement, en millisecondes.
pub const SLIDE_MS: u64 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
}

/// Bord latéral le plus proche du centre du panneau (au milieu exactement : gauche).
pub fn nearest_edge(rect: Transform) -> Edge {
    if rect.x + rect.w / 2.0 <= 0.5 {
        Edge::Left
    } else {
        Edge::Right
    }
}

/// Position horizontale (fraction du cadre) où le panneau est entièrement hors du cadre, de ce côté.
pub fn offscreen_x(rect: Transform, edge: Edge) -> f32 {
    match edge {
        Edge::Left => -rect.w,
        Edge::Right => 1.0,
    }
}

/// Décélération (cubique) : 0 à 0, 1 à 1, pas de plus en plus petits. Hors de 0 à 1 ou non finie : bornée.
pub fn eased(t: f32) -> f32 {
    if !t.is_finite() {
        return 0.0;
    }
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn progress(elapsed_ms: u64) -> f32 {
    eased(elapsed_ms as f32 / SLIDE_MS as f32)
}

/// Interpolation qui tombe exactement sur l'arrivée en fin de course (pas d'écart d'arrondi).
fn lerp(from: f32, to: f32, elapsed_ms: u64) -> f32 {
    if elapsed_ms >= SLIDE_MS {
        to
    } else {
        from + (to - from) * progress(elapsed_ms)
    }
}

/// Position x après `elapsed_ms` : entrée (du bord vers la position du panneau) ou sortie (l'inverse).
pub fn slide_x(rect: Transform, edge: Edge, entering: bool, elapsed_ms: u64) -> f32 {
    let (from, to) = if entering { (offscreen_x(rect, edge), rect.x) } else { (rect.x, offscreen_x(rect, edge)) };
    lerp(from, to, elapsed_ms)
}

/// Ce que le moteur doit appliquer à l'élément du tchat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChatFrame {
    /// Faux : élément masqué (rien à dessiner).
    pub visible: bool,
    /// Boîte à appliquer (x animé pendant le glissement).
    pub rect: Transform,
    /// Vrai tant que le glissement continue : l'appelant doit rappeler `frame` à courte échéance.
    pub moving: bool,
}

#[derive(Debug, Clone, Copy)]
enum Phase {
    Hidden,
    Shown,
    /// Glissement depuis `from_x` (position au moment du changement) vers la position finale ou le bord.
    Sliding { entering: bool, from_x: f32, start: Instant },
}

/// Boîte par défaut : bas à gauche (x 2 %, y 52 %, largeur 26 %, hauteur 44 %).
pub const DEFAULT_RECT: Transform = Transform { x: 0.02, y: 0.52, w: 0.26, h: 0.44 };

fn sane(r: Transform) -> Transform {
    let fix = |v: f32, d: f32| if v.is_finite() { v } else { d };
    Transform { x: fix(r.x, DEFAULT_RECT.x), y: fix(r.y, DEFAULT_RECT.y), w: fix(r.w, DEFAULT_RECT.w), h: fix(r.h, DEFAULT_RECT.h) }.clamped()
}

#[derive(Debug, Clone)]
pub struct ChatLayer {
    rect: Transform,
    shown: bool,
    phase: Phase,
}

impl Default for ChatLayer {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatLayer {
    pub fn new() -> Self {
        Self { rect: DEFAULT_RECT, shown: false, phase: Phase::Hidden }
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    pub fn rect(&self) -> Transform {
        self.rect
    }

    fn current_x(&self, now: Instant) -> f32 {
        match self.phase {
            Phase::Hidden => offscreen_x(self.rect, nearest_edge(self.rect)),
            Phase::Shown => self.rect.x,
            Phase::Sliding { entering, from_x, start } => self.sliding_x(entering, from_x, start, now),
        }
    }

    fn sliding_x(&self, entering: bool, from_x: f32, start: Instant, now: Instant) -> f32 {
        let to = if entering { self.rect.x } else { offscreen_x(self.rect, nearest_edge(self.rect)) };
        let ms = now.checked_duration_since(start).unwrap_or(Duration::ZERO).as_millis() as u64;
        lerp(from_x, to, ms)
    }

    /// Règle l'état voulu. Un changement d'affichage lance un glissement depuis la position courante ; une nouvelle
    /// boîte alors que le panneau est posé s'applique tout de suite, sans glisser.
    pub fn set(&mut self, shown: bool, rect: Transform, now: Instant) {
        let from_x = self.current_x(now);
        self.rect = sane(rect);
        if shown != self.shown {
            self.shown = shown;
            self.phase = Phase::Sliding { entering: shown, from_x, start: now };
        } else if matches!(self.phase, Phase::Shown | Phase::Hidden) {
            self.phase = if shown { Phase::Shown } else { Phase::Hidden };
        }
    }

    /// Image courante de l'animation à l'instant `now`.
    pub fn frame(&mut self, now: Instant) -> ChatFrame {
        if let Phase::Sliding { entering, from_x, start } = self.phase {
            let ms = now.checked_duration_since(start).unwrap_or(Duration::ZERO).as_millis() as u64;
            if ms >= SLIDE_MS {
                self.phase = if entering { Phase::Shown } else { Phase::Hidden };
            } else {
                let x = self.sliding_x(entering, from_x, start, now);
                return ChatFrame { visible: true, rect: Transform { x, ..self.rect }, moving: true };
            }
        }
        match self.phase {
            Phase::Hidden => ChatFrame { visible: false, rect: self.rect, moving: false },
            _ => ChatFrame { visible: true, rect: self.rect, moving: false },
        }
    }
}

/// Au plus ce nombre d'emotes animées à la fois (taille de la piscine d'éléments image du moteur).
pub const MAX_EMOTE_SLOTS: usize = 16;

/// Une emote animée à poser dans le panneau : fichier GIF et rectangle, en pixels du panneau.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatEmoteSlot {
    pub path: std::path::PathBuf,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Emote animée posée dans le canevas : pixels du canevas.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedEmote {
    pub path: std::path::PathBuf,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Position des emotes animées pour l'image d'animation `frame` : celle du panneau (boîte animée) plus la place de
/// chaque emote dans le panneau, donc le glissement déplace panneau et emotes du même décalage. Rien si le panneau
/// est masqué ; au plus `MAX_EMOTE_SLOTS`.
pub fn place_emotes(frame: &ChatFrame, slots: &[ChatEmoteSlot], canvas: (u32, u32)) -> Vec<PlacedEmote> {
    if !frame.visible {
        return Vec::new();
    }
    let (ox, oy) = (frame.rect.x * canvas.0 as f32, frame.rect.y * canvas.1 as f32);
    slots
        .iter()
        .take(MAX_EMOTE_SLOTS)
        .map(|s| PlacedEmote { path: s.path.clone(), x: ox + s.x, y: oy + s.y, width: s.width, height: s.height })
        .collect()
}
