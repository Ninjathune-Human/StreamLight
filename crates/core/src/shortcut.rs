//! Raccourci clavier global d'une scène : validation d'une combinaison, forme enregistrée, conversion au format
//! du plugin de raccourcis globaux et unicité entre scènes. Logique pure : ni Tauri ni Windows.
//!
//! La combinaison est enregistrée par touches **physiques** (noms de `KeyboardEvent.code`, indépendants de la
//! disposition du clavier) : `Ctrl+Alt+Digit1`. Forme canonique : modificateurs dans l'ordre Ctrl, Alt, Shift,
//! puis la touche, séparés par `+`.

use crate::scene::Scene;

/// Pourquoi une combinaison est refusée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Forme incorrecte : vide, modificateurs seuls, deux touches, modificateur répété.
    Malformed,
    /// Touche absente de la liste prise en charge.
    UnknownKey,
    /// Ni Ctrl, ni Alt, ni Maj (et pas une touche F13 à F24).
    NoModifier,
    /// La touche Windows n'est jamais acceptée.
    WindowsKey,
    /// Combinaison que Windows se réserve.
    Reserved,
}

impl Refusal {
    /// Phrase affichable (sous le champ de saisie).
    pub fn message(self) -> &'static str {
        match self {
            Refusal::Malformed => "Combinaison incorrecte",
            Refusal::UnknownKey => "Touche non prise en charge",
            Refusal::NoModifier => "Ajoute Ctrl, Alt ou Maj",
            Refusal::WindowsKey | Refusal::Reserved => "Combinaison réservée par Windows",
        }
    }
}

/// Un raccourci à enregistrer : la scène et la combinaison au format du plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registration {
    pub scene_id: String,
    pub plugin: String,
}

/// Touches nommées prises en charge : exactement celles que le plugin sait lire (noms de `KeyboardEvent.code`).
const NAMED: &[&str] = &[
    "Backquote", "Backslash", "BracketLeft", "BracketRight", "Comma", "Equal", "Minus", "Period", "Quote", "Semicolon", "Slash",
    "Backspace", "CapsLock", "Enter", "Space", "Tab", "Delete", "End", "Home", "Insert", "PageDown", "PageUp", "PrintScreen",
    "ScrollLock", "Pause", "ArrowDown", "ArrowLeft", "ArrowRight", "ArrowUp", "NumLock", "NumpadAdd", "NumpadDecimal",
    "NumpadDivide", "NumpadEnter", "NumpadMultiply", "NumpadSubtract", "NumpadEqual", "Escape",
];

fn is_supported_key(key: &str) -> bool {
    if NAMED.contains(&key) {
        return true;
    }
    let one_digit = |s: &str| s.len() == 1 && s.as_bytes()[0].is_ascii_digit();
    if let Some(d) = key.strip_prefix("Digit") {
        return one_digit(d);
    }
    if let Some(d) = key.strip_prefix("Numpad") {
        return one_digit(d);
    }
    if let Some(l) = key.strip_prefix("Key") {
        return l.len() == 1 && l.as_bytes()[0].is_ascii_uppercase();
    }
    function_key(key).is_some()
}

/// Numéro d'une touche de fonction F1 à F24.
fn function_key(key: &str) -> Option<u32> {
    let n = key.strip_prefix('F')?;
    if n.is_empty() || n.starts_with('0') || n.len() > 2 || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    n.parse().ok().filter(|n| (1..=24).contains(n))
}

/// Écriture canonique d'un nom de touche : la casse de ce qui est écrit est ignorée (`digit1` devient `Digit1`).
/// Un nom inconnu est rendu tel quel : il est refusé ensuite.
fn canonical_key(token: &str) -> String {
    if let Some(name) = NAMED.iter().find(|w| w.eq_ignore_ascii_case(token)) {
        return (*name).to_string();
    }
    let lower = token.to_ascii_lowercase();
    if let Some(d) = lower.strip_prefix("digit") {
        return format!("Digit{d}");
    }
    if let Some(d) = lower.strip_prefix("numpad") {
        return format!("Numpad{d}");
    }
    if let Some(l) = lower.strip_prefix("key") {
        return format!("Key{}", l.to_ascii_uppercase());
    }
    if let Some(n) = lower.strip_prefix('f') {
        if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
            return format!("F{n}");
        }
    }
    token.to_string()
}

/// Combinaison lue et vérifiée : modificateurs et nom canonique de la touche.
struct Parsed {
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: String,
}

fn parse(text: &str) -> Result<Parsed, Refusal> {
    let tokens: Vec<&str> = text.split('+').map(str::trim).collect();
    if tokens.iter().any(|t| t.is_empty()) {
        return Err(Refusal::Malformed);
    }
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    let mut key: Option<String> = None;
    for (i, token) in tokens.iter().enumerate() {
        let modifier = match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => Some(&mut ctrl),
            "alt" | "option" => Some(&mut alt),
            "shift" => Some(&mut shift),
            "meta" | "super" | "win" | "windows" | "cmd" | "command" | "metaleft" | "metaright" | "osleft" | "osright" => {
                return Err(Refusal::WindowsKey)
            }
            _ => None,
        };
        match modifier {
            Some(flag) => {
                // Le modificateur répété, ou placé après la touche, est une erreur de forme.
                if *flag || key.is_some() {
                    return Err(Refusal::Malformed);
                }
                *flag = true;
            }
            None => {
                if key.is_some() || i + 1 != tokens.len() {
                    return Err(Refusal::Malformed);
                }
                key = Some(canonical_key(token));
            }
        }
    }
    let key = key.ok_or(Refusal::Malformed)?;
    if !is_supported_key(&key) {
        return Err(Refusal::UnknownKey);
    }
    let any_modifier = ctrl || alt || shift;
    if !any_modifier && !function_key(&key).is_some_and(|n| n >= 13) {
        return Err(Refusal::NoModifier);
    }
    if RESERVED.iter().any(|r| r.0 == ctrl && r.1 == alt && r.2 == shift && r.3 == key) {
        return Err(Refusal::Reserved);
    }
    Ok(Parsed { ctrl, alt, shift, key })
}

/// Combinaisons que Windows se réserve : (Ctrl, Alt, Maj, touche), comparées exactement.
const RESERVED: [(bool, bool, bool, &str); 6] = [
    (false, true, false, "Tab"),
    (false, true, false, "F4"),
    (false, true, false, "Escape"),
    (true, false, false, "Escape"),
    (false, true, false, "Space"),
    (true, false, true, "Escape"),
];

fn join(p: &Parsed, ctrl: &str, alt: &str, shift: &str) -> String {
    let mut parts: Vec<&str> = Vec::with_capacity(4);
    if p.ctrl {
        parts.push(ctrl);
    }
    if p.alt {
        parts.push(alt);
    }
    if p.shift {
        parts.push(shift);
    }
    parts.push(&p.key);
    parts.join("+")
}

/// Forme enregistrée d'une combinaison valide (`Ctrl+Alt+Digit1`), ou la raison du refus.
pub fn normalize(text: &str) -> Result<String, Refusal> {
    parse(text).map(|p| join(&p, "Ctrl", "Alt", "Shift"))
}

/// Combinaison au format attendu par `tauri-plugin-global-shortcut` (`ctrl+alt+Digit1` : modificateurs en minuscules
/// puis nom de la touche physique), ou la raison du refus.
pub fn to_plugin_format(text: &str) -> Result<String, Refusal> {
    parse(text).map(|p| join(&p, "ctrl", "alt", "shift"))
}

/// Une autre scène qui a déjà cette combinaison (comparée sous sa forme canonique) ; `scene_id` est la scène qui la
/// demande, exclue de la recherche. `None` aussi pour une forme invalide.
pub fn conflict<'a>(scenes: &'a [Scene], scene_id: &str, combo: &str) -> Option<&'a Scene> {
    let wanted = normalize(combo).ok()?;
    scenes
        .iter()
        .filter(|s| s.id != scene_id)
        .find(|s| s.shortcut.as_deref().and_then(|c| normalize(c).ok()).as_deref() == Some(wanted.as_str()))
}

/// Raccourcis à enregistrer, dans l'ordre des scènes : une forme invalide est écartée et, pour une combinaison en
/// double, la première scène la garde.
pub fn registrations(scenes: &[Scene]) -> Vec<Registration> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for s in scenes {
        let Some(text) = s.shortcut.as_deref() else { continue };
        let Ok(canonical) = normalize(text) else { continue };
        if seen.contains(&canonical) {
            continue;
        }
        let Ok(plugin) = to_plugin_format(text) else { continue };
        seen.push(canonical);
        out.push(Registration { scene_id: s.id.clone(), plugin });
    }
    out
}
