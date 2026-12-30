//! Thèmes d'écrans d'attente : un dossier `<id>/` avec `theme.json` et, pour chaque boucle (starting, pause,
//! ending), une vidéo et une affiche. Ce module lit et contrôle les dossiers ; il ne lance rien.
//!
//! Emplacements : thèmes livrés (ressources de l'installateur, dossier `themes/`) et thèmes de l'utilisateur
//! (`%APPDATA%\obs-leger\themes\<id>\`). À identifiant égal, celui de l'utilisateur prévaut. Un thème invalide
//! est ignoré avec une ligne de journal, sans jamais empêcher le démarrage.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::scene::CLIPS;

/// Poids maximal d'un fichier de thème (le contrôle `tools/themes/verifier.mjs` applique la même borne).
pub const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
/// Poids maximal du fichier d'un thème personnel (vidéo ou image libre importée par l'utilisateur).
pub const MAX_PERSONAL_BYTES: u64 = 500 * 1024 * 1024;
/// Taille maximale du manifeste.
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeClip {
    /// Fichier du fond : vidéo (boucle) ou, pour un thème personnel, image.
    pub video: PathBuf,
    /// Affiche (vignette du menu) ; facultative pour un thème personnel.
    pub poster: Option<PathBuf>,
}

/// Extensions d'image acceptées comme fond.
pub const IMAGE_EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "gif"];

impl ThemeClip {
    /// Vrai quand le fond est une image fixe (ou un GIF) plutôt qu'une vidéo, d'après l'extension du fichier.
    pub fn is_image(&self) -> bool {
        self.video
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.as_str()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub id: String,
    /// Nom en français.
    pub name: String,
    pub dir: PathBuf,
    /// Thème créé par l'import d'un fichier libre : affiche facultative, borne de poids de 500 Mo.
    pub personal: bool,
    /// Identifiant de l'effet (dossier `shaders/<id>/`) qui dessine les écrans du thème ; `None` pour un thème vidéo.
    /// Dans un thème shader, le `video` de chaque boucle est un chemin vide : seule l'affiche existe.
    pub shader: Option<String>,
    /// Couleur de texte du thème (`#rrggbb`), donnée aux textes du fond qui n'ont pas de couleur à eux.
    pub text_color: Option<String>,
    pub clips: BTreeMap<String, ThemeClip>,
}

#[derive(Deserialize)]
struct Names {
    fr: String,
}

#[derive(Deserialize)]
struct ClipFiles {
    #[serde(default)]
    video: Option<String>,
    #[serde(default)]
    poster: Option<String>,
}

#[derive(Deserialize)]
struct Manifest {
    schema: u32,
    id: String,
    name: Names,
    #[serde(default)]
    personal: bool,
    /// `video` (par défaut) ou `shader`.
    #[serde(default)]
    render: Option<String>,
    /// Identifiant de l'effet, exigé pour `render: shader`.
    #[serde(default)]
    effect: Option<String>,
    #[serde(default)]
    text_color: Option<String>,
    scenes: BTreeMap<String, ClipFiles>,
}

/// Identifiant valable : minuscules, chiffres et tirets, 1 à 64 caractères.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Longueur maximale d'un nom de fichier, en octets.
pub const MAX_NAME_BYTES: usize = 100;

/// Nom de fichier simple : jamais de séparateur ni de `..` (un manifeste ne sort pas de son dossier).
pub fn is_plain_file_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= MAX_NAME_BYTES && !n.contains(['/', '\\', ':']) && n != "." && n != ".."
}

/// Lit le manifeste d'un dossier de thème et en contrôle les fichiers. L'erreur est une phrase pour le journal.
pub fn load_theme(dir: &Path) -> Result<Theme, String> {
    let manifest_path = dir.join("theme.json");
    let meta = std::fs::metadata(&manifest_path).map_err(|_| "theme.json absent".to_string())?;
    if meta.len() > MAX_MANIFEST_BYTES {
        return Err("theme.json trop gros".to_string());
    }
    let text = std::fs::read_to_string(&manifest_path).map_err(|e| format!("theme.json illisible : {e}"))?;
    let m: Manifest = serde_json::from_str(&text).map_err(|e| format!("theme.json mal formé : {e}"))?;
    if m.schema != 1 {
        return Err(format!("schéma {} non pris en charge", m.schema));
    }
    if !is_valid_id(&m.id) {
        return Err(format!("identifiant « {} » invalide", m.id));
    }
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if folder != m.id {
        return Err(format!("le dossier « {folder} » ne porte pas l'identifiant « {} »", m.id));
    }
    if m.name.fr.trim().is_empty() || m.name.fr.chars().count() > 60 {
        return Err("nom français absent ou trop long".to_string());
    }
    let shader = match m.render.as_deref() {
        None | Some("video") => None,
        Some("shader") => {
            if m.personal {
                return Err("un thème personnel ne peut pas être un thème shader".to_string());
            }
            let effect = m.effect.as_deref().ok_or_else(|| "effet du thème shader absent".to_string())?;
            if !is_valid_id(effect) {
                return Err(format!("effet « {effect} » invalide"));
            }
            Some(effect.to_string())
        }
        Some(other) => return Err(format!("mode de rendu « {other} » inconnu")),
    };
    let mut clips = BTreeMap::new();
    for clip in CLIPS {
        let files = m.scenes.get(clip).ok_or_else(|| format!("boucle « {clip} » absente"))?;
        if files.poster.is_none() && !m.personal {
            return Err(format!("affiche de la boucle « {clip} » absente"));
        }
        let limit = if m.personal { MAX_PERSONAL_BYTES } else { MAX_FILE_BYTES };
        let video = match (&shader, &files.video) {
            (Some(_), Some(_)) => return Err(format!("boucle « {clip} » : un thème shader n'a pas de vidéo")),
            (Some(_), None) => None,
            (None, Some(v)) => Some(v),
            (None, None) => return Err(format!("vidéo de la boucle « {clip} » absente")),
        };
        for name in video.into_iter().chain(files.poster.as_ref()) {
            if !is_plain_file_name(name) {
                return Err(format!("nom de fichier « {name} » refusé"));
            }
            let meta = std::fs::metadata(dir.join(name)).map_err(|_| format!("fichier « {name} » manquant"))?;
            if !meta.is_file() {
                return Err(format!("« {name} » n'est pas un fichier"));
            }
            if meta.len() > limit {
                return Err(format!("fichier « {name} » trop lourd ({} octets, maximum {limit})", meta.len()));
            }
        }
        clips.insert(
            clip.to_string(),
            ThemeClip { video: video.map(|v| dir.join(v)).unwrap_or_default(), poster: files.poster.as_ref().map(|p| dir.join(p)) },
        );
    }
    Ok(Theme { id: m.id, name: m.name.fr.trim().to_string(), dir: dir.to_path_buf(), personal: m.personal, shader, text_color: m.text_color.as_deref().and_then(crate::text_style::normalize_hex), clips })
}

/// Thèmes d'un dossier parent ; les invalides sont ignorés et décrits dans `log`.
fn scan(root: &Path, source: &str, log: &mut Vec<String>) -> Vec<Theme> {
    let Ok(read) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = read.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    let mut out = Vec::new();
    for dir in dirs {
        match load_theme(&dir) {
            Ok(t) => out.push(t),
            Err(why) => log.push(format!("thème {source} ignoré ({}) : {why}", dir.display())),
        }
    }
    out
}

/// Catalogue : thèmes livrés, puis ceux de l'utilisateur (qui remplacent un thème livré de même identifiant).
/// Trié par identifiant. `log` reçoit une ligne par thème ignoré ou remplacé.
pub fn load_catalog(builtin: &[PathBuf], user: Option<&Path>, log: &mut Vec<String>) -> Vec<Theme> {
    let mut by_id: BTreeMap<String, Theme> = BTreeMap::new();
    for root in builtin {
        for t in scan(root, "livré", log) {
            by_id.entry(t.id.clone()).or_insert(t);
        }
    }
    if let Some(root) = user {
        for t in scan(root, "de l'utilisateur", log) {
            if by_id.contains_key(&t.id) {
                log.push(format!("thème « {} » de l'utilisateur : il remplace le thème livré", t.id));
            }
            by_id.insert(t.id.clone(), t);
        }
    }
    by_id.into_values().collect()
}

/// Couleur de texte du thème du fond d'une scène (premier élément `Background`), si le catalogue la connaît.
pub fn background_text_color<'a>(items: &[crate::scene::SceneItem], themes: &'a [Theme]) -> Option<&'a str> {
    items.iter().find_map(|i| match &i.kind {
        crate::scene::ItemKind::Background { theme, .. } => themes.iter().find(|t| &t.id == theme).and_then(|t| t.text_color.as_deref()),
        _ => None,
    })
}
