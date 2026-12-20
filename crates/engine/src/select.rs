//! Choix du périphérique par défaut parmi ceux que libobs énumère (caméra DirectShow, moniteur).
//! Pur et sans libobs : testé sous Linux.

/// Un périphérique tel que la liste de propriétés libobs le donne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Nom affiché.
    pub name: String,
    /// Valeur à enregistrer dans le réglage (`video_device_id`, `monitor_id`).
    pub id: String,
    pub disabled: bool,
}

/// Fragments (en minuscules) des noms de caméras virtuelles ou de logiciels qui en fabriquent une.
const VIRTUAL_MARKERS: &[&str] = &[
    "virtual", "obs", "snap camera", "manycam", "droidcam", "ndi", "iriun", "camo", "xsplit", "vtuber",
    "streamlabs", "corrig", "facecam custom", "driverfacecam",
];

pub fn is_virtual_camera(name: &str) -> bool {
    let n = name.to_lowercase();
    VIRTUAL_MARKERS.iter().any(|m| n.contains(m))
}

/// Indice de la caméra à utiliser : la première caméra physique, de préférence une Elgato Facecam ;
/// une caméra virtuelle seulement s'il n'y a rien d'autre. `None` si aucune caméra utilisable.
pub fn pick_webcam(devices: &[Device]) -> Option<usize> {
    let usable = |d: &Device| !d.disabled && !d.id.trim().is_empty();
    let physical = |d: &Device| usable(d) && !is_virtual_camera(&d.name);
    devices
        .iter()
        .position(|d| physical(d) && d.name.to_lowercase().contains("facecam"))
        .or_else(|| devices.iter().position(physical))
        .or_else(|| devices.iter().position(usable))
}

/// Comme `pick_webcam`, mais le choix explicite de l'utilisateur prime, y compris une caméra
/// virtuelle. Si la caméra choisie est absente, repli sur le choix par défaut et `true` en second.
pub fn pick_webcam_preferred(devices: &[Device], preferred: Option<&str>) -> (Option<usize>, bool) {
    if let Some(name) = preferred.map(str::trim).filter(|n| !n.is_empty()) {
        if let Some(i) = devices.iter().position(|d| !d.disabled && !d.id.trim().is_empty() && d.name == name) {
            return (Some(i), false);
        }
        return (pick_webcam(devices), true);
    }
    (pick_webcam(devices), false)
}

/// Indice du moniteur à capturer : celui dont le nom contient « principal » ou « primary », sinon le premier.
pub fn pick_monitor(devices: &[Device]) -> Option<usize> {
    let usable = |d: &Device| !d.disabled && !d.id.trim().is_empty();
    devices
        .iter()
        .position(|d| {
            let n = d.name.to_lowercase();
            usable(d) && (n.contains("primary") || n.contains("principal"))
        })
        .or_else(|| devices.iter().position(usable))
}

/// Titre que la page avatar donne à sa fenêtre en mode Incrustation ; le navigateur y ajoute son nom
/// (« StreamLight Avatar - Brave »), d'où une recherche par inclusion.
pub const AVATAR_WINDOW_TITLE: &str = "StreamLight Avatar";

/// Indice de la fenêtre de la page avatar dans la liste `window` de la capture de fenêtre : la première fenêtre
/// utilisable dont le nom contient le titre, sans tenir compte de la casse. `None` si la page n'est pas ouverte
/// en mode Incrustation.
pub fn pick_avatar_window(windows: &[Device]) -> Option<usize> {
    let wanted = AVATAR_WINDOW_TITLE.to_lowercase();
    windows.iter().position(|w| !w.disabled && !w.id.trim().is_empty() && w.name.to_lowercase().contains(&wanted))
}
