use crate::countdown::Countdown;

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
    /// Fond animé plein cadre, toujours au plus bas : boucle `clip` (starting, pause ou ending) du thème `theme`.
    Background { theme: String, clip: String },
    /// Musique de la scène : fichier du dossier des musiques, jouée en boucle tant que la scène est à l'antenne.
    /// Un seul par scène, sans boîte (le `transform` est ignoré).
    Music { file: String },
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

/// Thème livré par défaut.
pub const DEFAULT_THEME: &str = "nocturne";
/// Boucles d'un thème, dans l'ordre des écrans d'attente.
pub const CLIPS: [&str; 3] = ["starting", "pause", "ending"];

fn background(clip: &str) -> SceneItem {
    item(ItemKind::Background { theme: DEFAULT_THEME.into(), clip: clip.into() }, Transform::FULL)
}

fn text(t: &str, x: f32, y: f32, w: f32, h: f32) -> SceneItem {
    item(ItemKind::Text(t.into()), Transform { x, y, w, h })
}

/// Zones sûres communes à tous les thèmes : titre dans le tiers supérieur, compte à rebours au centre,
/// sous-titre dessous.
const TITLE: (f32, f32, f32, f32) = (0.10, 0.12, 0.80, 0.16);
const CENTER: (f32, f32, f32, f32) = (0.30, 0.42, 0.40, 0.16);
const SUBTITLE: (f32, f32, f32, f32) = (0.15, 0.64, 0.70, 0.10);

fn zone(t: &str, z: (f32, f32, f32, f32)) -> SceneItem {
    text(t, z.0, z.1, z.2, z.3)
}

fn countdown_at(z: (f32, f32, f32, f32)) -> SceneItem {
    item(ItemKind::Countdown(Countdown::new(crate::countdown::DEFAULT_DURATION)), Transform { x: z.0, y: z.1, w: z.2, h: z.3 })
}

/// Scène Pause : fond calme, titre, sous-titre, « Retour dans » et compte à rebours (5 minutes par défaut).
pub fn pause_scene() -> Scene {
    scene(
        "Pause",
        vec![
            background("pause"),
            zone("Pause", TITLE),
            zone("Je reviens dans quelques minutes", (0.15, 0.30, 0.70, 0.08)),
            zone("Retour dans", (0.35, 0.40, 0.30, 0.06)),
            countdown_at((0.30, 0.47, 0.40, 0.16)),
        ],
    )
}

/// Migration du fichier de scènes de la version 1 à la version 2 : scène Pause avant Fin, fond Nocturne en
/// bas de Démarrage et de Fin s'ils n'en ont pas. Rien d'autre n'est touché. Vrai si quelque chose a changé.
pub fn migrate_v1_to_v2(scenes: &mut Vec<Scene>) -> bool {
    let mut changed = false;
    if !scenes.iter().any(|s| s.name == "Pause") {
        let at = scenes.iter().position(|s| s.name == "Fin").unwrap_or(scenes.len());
        scenes.insert(at, pause_scene());
        changed = true;
    }
    for (name, clip) in [("Démarrage", "starting"), ("Fin", "ending")] {
        if let Some(s) = scenes.iter_mut().find(|s| s.name == name) {
            if !s.items.iter().any(|i| matches!(i.kind, ItemKind::Background { .. })) {
                s.items.insert(0, background(clip));
                changed = true;
            }
        }
    }
    changed
}

pub fn default_scenes() -> Vec<Scene> {
    vec![
        scene(
            "Démarrage",
            vec![
                background("starting"),
                zone("Le direct commence bientôt", TITLE),
                countdown_at(CENTER),
                zone("Bienvenue", SUBTITLE),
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
        pause_scene(),
        scene(
            "Fin",
            vec![
                background("ending"),
                zone("Merci d'avoir regardé", TITLE),
                zone("À bientôt pour le prochain direct", SUBTITLE),
            ],
        ),
    ]
}
