use crate::countdown::Countdown;
use std::time::SystemTime;

/// Rectangle in normalized frame coordinates (0.0 to 1.0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Transform {
    pub const FULL: Transform = Transform { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };

    /// Keeps the rectangle inside the frame: sizes in 0..=1, then position so that x+w <= 1 and y+h <= 1.
    pub fn clamped(self) -> Transform {
        let w = self.w.clamp(0.0, 1.0);
        let h = self.h.clamp(0.0, 1.0);
        Transform {
            x: self.x.clamp(0.0, 1.0 - w),
            y: self.y.clamp(0.0, 1.0 - h),
            w,
            h,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    Screen,
    Webcam,
    Text(String),
    Countdown(Countdown),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneItem {
    pub kind: ItemKind,
    pub transform: Transform,
    /// Image retournée horizontalement (miroir) ; ne concerne que la webcam, désactivé par défaut.
    pub mirror: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub name: String,
    pub items: Vec<SceneItem>,
}

fn item(kind: ItemKind, transform: Transform) -> SceneItem {
    SceneItem { kind, transform, mirror: false }
}

fn scene(name: &str, items: Vec<SceneItem>) -> Scene {
    Scene { name: name.to_string(), items }
}

/// Donne une cible aux comptes à rebours encore « non définis » (`UNIX_EPOCH`) : `now + delay`.
/// L'instant est injecté : ce module reste pur.
pub fn set_unset_countdowns(scenes: &mut [Scene], now: SystemTime, delay: std::time::Duration) {
    for it in scenes.iter_mut().flat_map(|s| s.items.iter_mut()) {
        if let ItemKind::Countdown(c) = &mut it.kind {
            if c.target == SystemTime::UNIX_EPOCH {
                // Sous Windows SystemTime a une borne : un dépassement laisse la cible non définie.
                if let Some(t) = now.checked_add(delay) {
                    c.target = t;
                }
            }
        }
    }
}

pub fn default_scenes() -> Vec<Scene> {
    vec![
        scene(
            "Démarrage",
            vec![
                // UNIX_EPOCH means "unset": the UI sets the real target time.
                item(
                    ItemKind::Countdown(Countdown { target: SystemTime::UNIX_EPOCH }),
                    Transform { x: 0.25, y: 0.40, w: 0.50, h: 0.20 },
                ),
                item(
                    ItemKind::Text("La session commence bientôt".into()),
                    Transform { x: 0.10, y: 0.20, w: 0.80, h: 0.15 },
                ),
            ],
        ),
        scene("Jeu", vec![item(ItemKind::Screen, Transform::FULL)]),
        scene(
            "Jeu + Webcam",
            vec![
                item(ItemKind::Screen, Transform::FULL),
                item(ItemKind::Webcam, Transform { x: 0.72, y: 0.70, w: 0.26, h: 0.26 }),
            ],
        ),
        scene("Webcam", vec![item(ItemKind::Webcam, Transform::FULL)]),
        scene(
            "Fin",
            vec![item(
                ItemKind::Text("Merci d'avoir regardé".into()),
                Transform { x: 0.10, y: 0.40, w: 0.80, h: 0.20 },
            )],
        ),
    ]
}
