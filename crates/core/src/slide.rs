//! Transition « Glissement » : les éléments Écran et Webcam glissent au lieu de recouvrir l'écran. Logique pure :
//! le temps vient de l'appelant, rien n'est lancé ici. L'appelant applique les `Step` au moteur (positions des
//! éléments) à chaque tick, et met la scène visée à l'antenne à la coupe.
//!
//! Déroulé d'un passage de la scène A (à l'antenne) à la scène B :
//! 1. sortie (250 ms, cubique entrante) des éléments de A absents de B, vers le bord le plus proche de leur
//!    centre ; sautée si rien ne sort ;
//! 2. coupe vers B ;
//! 3. entrée (350 ms, cubique sortante) dans B : un élément commun va de sa position dans A à sa position dans B,
//!    un élément nouveau vient du bord le plus proche de son centre.
//!
//! Une demande reçue pendant le mouvement repart de la position AFFICHÉE à cet instant (jamais d'un saut).

use std::time::{Duration, SystemTime};

use crate::scene::{ItemKind, Scene, Transform};

/// Durée de la sortie, en millisecondes.
pub const EXIT_MS: u64 = 250;
/// Durée de l'entrée, en millisecondes.
pub const ENTER_MS: u64 = 350;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
    Screen,
    Webcam,
}

/// Un élément Écran ou Webcam visible d'une scène.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// Rang dans la liste des éléments VISIBLES de la scène (celle que reçoit le moteur).
    pub index: usize,
    pub kind: PieceKind,
    pub rect: Transform,
    pub mirror: bool,
}

/// Position d'un élément à appliquer au moteur. Peut sortir du cadre (jamais bornée).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub index: usize,
    pub rect: Transform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// Éléments Écran et Webcam visibles de la scène ; les masqués comptent comme absents.
pub fn pieces(scene: &Scene) -> Vec<Piece> {
    scene
        .items
        .iter()
        .filter(|i| i.visible)
        .enumerate()
        .filter_map(|(index, i)| {
            let kind = match i.kind {
                ItemKind::Screen => PieceKind::Screen,
                ItemKind::Webcam => PieceKind::Webcam,
                _ => return None,
            };
            Some(Piece { index, kind, rect: i.transform, mirror: i.mirror })
        })
        .collect()
}

/// Bord du cadre le plus proche du centre de `t` ; égalité : gauche, droite, haut, bas.
pub fn nearest_edge(t: Transform) -> Edge {
    let (cx, cy) = (t.x + t.w / 2.0, t.y + t.h / 2.0);
    let mut best = (cx, Edge::Left);
    for (d, e) in [(1.0 - cx, Edge::Right), (cy, Edge::Top), (1.0 - cy, Edge::Bottom)] {
        if d < best.0 {
            best = (d, e);
        }
    }
    best.1
}

/// Même rectangle poussé juste hors du cadre par `edge` (taille inchangée).
pub fn offscreen(t: Transform, edge: Edge) -> Transform {
    match edge {
        Edge::Left => Transform { x: -t.w, ..t },
        Edge::Right => Transform { x: 1.0, ..t },
        Edge::Top => Transform { y: -t.h, ..t },
        Edge::Bottom => Transform { y: 1.0, ..t },
    }
}

/// Cubique entrante (accélération), bornée à 0..1.
pub fn ease_in(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * p
}

/// Cubique sortante (décélération), bornée à 0..1.
pub fn ease_out(p: f32) -> f32 {
    let q = 1.0 - p.clamp(0.0, 1.0);
    1.0 - q * q * q
}

/// Interpolation linéaire ; `p >= 1` rend exactement `b`, `p <= 0` exactement `a`.
pub fn lerp(a: Transform, b: Transform, p: f32) -> Transform {
    if p >= 1.0 {
        return b;
    }
    if p <= 0.0 {
        return a;
    }
    let f = |x: f32, y: f32| x + (y - x) * p;
    Transform { x: f(a.x, b.x), y: f(a.y, b.y), w: f(a.w, b.w), h: f(a.h, b.h) }
}

/// Correspondance par type et par rang : le premier Écran de A avec le premier Écran de B, la première Webcam
/// avec la première Webcam. Rend des paires (position dans `a`, position dans `b`), triées par position dans `a`.
pub fn matching(a: &[Piece], b: &[Piece]) -> Vec<(usize, usize)> {
    let mut used = vec![false; b.len()];
    let mut out = Vec::new();
    for (i, p) in a.iter().enumerate() {
        if let Some(j) = b.iter().enumerate().position(|(j, q)| !used[j] && q.kind == p.kind) {
            used[j] = true;
            out.push((i, j));
        }
    }
    out
}

/// Ce que l'appelant doit faire.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Placer ces éléments de la scène à l'antenne.
    Frames(Vec<Frame>),
    /// Coupe : régler les positions de départ de `scene` (`start`), puis la mettre à l'antenne.
    Cut { scene: String, start: Vec<Frame> },
}

#[derive(Debug, Clone, Copy)]
enum Ease {
    In,
    Out,
}

#[derive(Debug, Clone)]
struct Anim {
    index: usize,
    from: Transform,
    to: Transform,
    start: SystemTime,
    ms: u64,
    ease: Ease,
    /// Position tenue (rien à envoyer au moteur), gardée pour connaître la position affichée.
    silent: bool,
    done: bool,
}

impl Anim {
    fn hold(index: usize, at: Transform, start: SystemTime) -> Anim {
        Anim { index, from: at, to: at, start, ms: 0, ease: Ease::Out, silent: true, done: true }
    }

    /// Position à `now` et vrai quand l'animation est finie (alors exactement `to`).
    fn value(&self, now: SystemTime) -> (Transform, bool) {
        let elapsed = now.duration_since(self.start).unwrap_or_default().as_secs_f32() * 1000.0;
        if self.ms == 0 || elapsed >= self.ms as f32 {
            return (self.to, true);
        }
        let p = elapsed / self.ms as f32;
        let e = match self.ease {
            Ease::In => ease_in(p),
            Ease::Out => ease_out(p),
        };
        (lerp(self.from, self.to, e), false)
    }
}

#[derive(Debug)]
struct Motion {
    /// Scène à l'antenne dont les éléments bougent.
    scene: String,
    anims: Vec<Anim>,
}

#[derive(Debug)]
struct Pending {
    target: String,
    target_pieces: Vec<Piece>,
    /// (index de l'élément de la scène à l'antenne, rang dans `target_pieces`).
    matched: Vec<(usize, usize)>,
    cut_at: SystemTime,
}

/// Séquence d'un glissement : un seul à la fois, sans file d'attente.
#[derive(Debug, Default)]
pub struct Slide {
    motion: Option<Motion>,
    pending: Option<Pending>,
}

impl Slide {
    /// Vrai tant qu'une sortie, une coupe ou une entrée est en cours.
    pub fn is_active(&self) -> bool {
        self.pending.is_some() || self.motion.is_some()
    }

    /// Demande de passage de `on_air` à `target` (nouvelle cible : la précédente est oubliée). Les éléments en
    /// mouvement partent de leur position affichée à `now`. Rend la coupe tout de suite quand rien ne sort.
    pub fn begin(&mut self, on_air: &Scene, target: &Scene, now: SystemTime) -> Vec<Step> {
        let registered = pieces(on_air);
        let displayed: Vec<Piece> = registered
            .iter()
            .map(|p| Piece { rect: self.displayed(&on_air.name, p, now), ..*p })
            .collect();
        let target_pieces = pieces(target);
        let pairs = matching(&displayed, &target_pieces);
        let mut anims = Vec::new();
        let mut matched = Vec::new();
        let mut exiting = false;
        for (i, p) in displayed.iter().enumerate() {
            if let Some(&(_, j)) = pairs.iter().find(|(a, _)| *a == i) {
                matched.push((p.index, j));
                anims.push(Anim::hold(p.index, p.rect, now));
            } else {
                exiting = true;
                anims.push(Anim {
                    index: p.index,
                    from: p.rect,
                    to: offscreen(p.rect, nearest_edge(p.rect)),
                    start: now,
                    ms: EXIT_MS,
                    ease: Ease::In,
                    silent: false,
                    done: false,
                });
            }
        }
        self.pending = Some(Pending {
            target: target.name.clone(),
            target_pieces,
            matched,
            cut_at: now + Duration::from_millis(EXIT_MS),
        });
        if !exiting {
            // Rien ne sort : phase de sortie sautée. Les positions tenues servent de départ aux éléments communs.
            self.motion = Some(Motion { scene: on_air.name.clone(), anims });
            return vec![self.cut(now)];
        }
        self.motion = Some(Motion { scene: on_air.name.clone(), anims });
        Vec::new()
    }

    /// Avance à `now` : positions de la phase en cours, ou coupe quand son heure est venue.
    pub fn poll(&mut self, now: SystemTime) -> Vec<Step> {
        if self.pending.as_ref().is_some_and(|p| now >= p.cut_at) {
            return vec![self.cut(now)];
        }
        let Some(m) = &mut self.motion else { return Vec::new() };
        let mut frames = Vec::new();
        for a in m.anims.iter_mut().filter(|a| !a.silent && !a.done) {
            let (rect, finished) = a.value(now);
            frames.push(Frame { index: a.index, rect });
            a.done = finished;
        }
        if self.pending.is_none() && m.anims.iter().all(|a| a.silent || a.done) {
            self.motion = None;
        }
        if frames.is_empty() {
            Vec::new()
        } else {
            vec![Step::Frames(frames)]
        }
    }

    /// Abandonne le mouvement (autre transition demandée, échec de la coupe) : rend les positions enregistrées de la
    /// scène à l'antenne s'il y avait un mouvement, rien sinon.
    pub fn cancel(&mut self, on_air: &Scene) -> Vec<Frame> {
        let moving = self.motion.is_some();
        self.motion = None;
        self.pending = None;
        if !moving {
            return Vec::new();
        }
        pieces(on_air).into_iter().map(|p| Frame { index: p.index, rect: p.rect }).collect()
    }

    /// Position affichée de `p` à `now` (celle de son animation en cours, sinon l'enregistrée).
    fn displayed(&self, scene: &str, p: &Piece, now: SystemTime) -> Transform {
        match &self.motion {
            Some(m) if m.scene == scene => m.anims.iter().find(|a| a.index == p.index).map_or(p.rect, |a| a.value(now).0),
            _ => p.rect,
        }
    }

    /// Coupe : départ de l'entrée dans la scène visée.
    fn cut(&mut self, now: SystemTime) -> Step {
        let held: Vec<(usize, Transform)> = self
            .motion
            .as_ref()
            .map(|m| m.anims.iter().filter(|a| a.silent).map(|a| (a.index, a.to)).collect())
            .unwrap_or_default();
        let Some(p) = self.pending.take() else { return Step::Cut { scene: String::new(), start: Vec::new() } };
        let mut anims = Vec::new();
        for (j, piece) in p.target_pieces.iter().enumerate() {
            let from = p
                .matched
                .iter()
                .find(|(_, b)| *b == j)
                .and_then(|(a_index, _)| held.iter().find(|(i, _)| i == a_index).map(|(_, r)| *r))
                .unwrap_or_else(|| offscreen(piece.rect, nearest_edge(piece.rect)));
            anims.push(Anim { index: piece.index, from, to: piece.rect, start: now, ms: ENTER_MS, ease: Ease::Out, silent: false, done: false });
        }
        let start = anims.iter().map(|a| Frame { index: a.index, rect: a.from }).collect();
        self.motion = if anims.is_empty() { None } else { Some(Motion { scene: p.target.clone(), anims }) };
        Step::Cut { scene: p.target, start }
    }
}
