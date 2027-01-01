use crate::countdown::Countdown;
use crate::text_style::TextBody;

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
    Text(TextBody),
    Countdown(Countdown),
    /// Fond animé plein cadre, toujours au plus bas : boucle `clip` (starting, pause ou ending) du thème `theme`.
    Background { theme: String, clip: String },
    /// Musique de la scène : fichier du dossier des musiques, jouée en boucle tant que la scène est à l'antenne.
    /// Un seul par scène, sans boîte (le `transform` est ignoré).
    Music { file: String },
    /// Avatar animé : capture de la fenêtre de la page avatar (titre « StreamLight Avatar »), fond vert retiré
    /// par une incrustation. Un seul par scène.
    Avatar,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneItem {
    pub kind: ItemKind,
    pub transform: Transform,
    /// Image retournée horizontalement (miroir) ; ne concerne que la webcam, désactivé par défaut.
    pub mirror: bool,
    /// Calque affiché à l'antenne ; `false` : il reste dans la scène mais n'est pas mis à l'antenne (interrupteur de la fiche).
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// Identifiant stable (minuscules, chiffres, tirets), enregistré dans `scenes.json` : il survit à un
    /// changement de nom et sert d'adresse `streamlight://scene/<id>`. Vide tant qu'il n'a pas été attribué.
    pub id: String,
    pub name: String,
    pub items: Vec<SceneItem>,
    /// Transition jouée à l'arrivée sur cette scène (identifiant d'un dossier `transitions/`) ; `None` : coupe franche.
    pub transition: Option<String>,
    /// Raccourci clavier global qui choisit cette scène, même quand un jeu a le focus : combinaison de touches physiques
    /// (`Ctrl+Alt+Digit1`, voir `crate::shortcut`) ; `None` : aucun.
    pub shortcut: Option<String>,
    /// Son du jeu (tranche « Jeu ») coupé tant que cette scène est à l'antenne.
    pub game_muted: bool,
}

impl Scene {
    /// Même contenu à l'antenne : la transition d'arrivée, le raccourci et la coupure du son du jeu peuvent différer (ils ne reconstruisent pas la scène).
    pub fn same_content(&self, other: &Scene) -> bool {
        self.id == other.id && self.name == other.name && self.items == other.items
    }
}

fn item(kind: ItemKind, transform: Transform) -> SceneItem {
    SceneItem { kind, transform, mirror: false, visible: true }
}

fn scene(name: &str, items: Vec<SceneItem>) -> Scene {
    Scene { id: default_id_for(name).unwrap_or_default().to_string(), name: name.to_string(), items, transition: None, shortcut: None, game_muted: false }
}

/// Longueur maximale d'un identifiant de scène.
pub const MAX_ID_CHARS: usize = 40;

/// Identifiant valide : 1 à 40 caractères parmi `a-z`, `0-9` et `-`.
pub fn is_valid_scene_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID_CHARS && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Identifiant fixe des scènes livrées, retrouvé par leur nom (fichier créé avant les identifiants).
pub fn default_id_for(name: &str) -> Option<&'static str> {
    Some(match name {
        "Démarrage" => "demarrage",
        "Jeu" => "jeu",
        "Jeu + Webcam" => "jeu-webcam",
        "Webcam" => "webcam",
        "Pause" => "pause",
        "Fin" => "fin",
        _ => return None,
    })
}

/// Complète les identifiants manquants, invalides ou en double (le premier garde le sien). Une scène livrée
/// reçoit son identifiant fixe, les autres celui que renvoie `fresh`. Vrai si quelque chose a changé.
pub fn ensure_ids(scenes: &mut [Scene], mut fresh: impl FnMut() -> String) -> bool {
    let mut changed = false;
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    for s in scenes.iter_mut() {
        if is_valid_scene_id(&s.id) && !used.contains(&s.id) {
            used.insert(s.id.clone());
            continue;
        }
        let mut next = default_id_for(&s.name).map(str::to_string).filter(|d| !used.contains(d));
        while next.is_none() {
            let candidate = fresh();
            if is_valid_scene_id(&candidate) && !used.contains(&candidate) {
                next = Some(candidate);
            }
        }
        let next = next.unwrap_or_default();
        used.insert(next.clone());
        s.id = next;
        changed = true;
    }
    changed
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
