//! Raccourcis de scènes pour le Stream Deck : un fichier `.url` par scène dans un dossier de l'utilisateur,
//! que l'on glisse sur une touche. Le fichier contient l'adresse `streamlight://scene/<id>` et une icône
//! `.ico`. Tout est du fichier ordinaire : rien ici ne dépend de Tauri ni de Windows.
//!
//! Format du `.url` : fichier INI `[InternetShortcut]` avec `URL=`, `IconFile=` et `IconIndex=` (propriétés
//! PID_IS_URL, PID_IS_ICONFILE et PID_IS_ICONINDEX de l'objet « Internet Shortcut » de Windows).
//! Format de l'icône : conteneur ICO (ICONDIR puis ICONDIRENTRY, 0 pour 256 pixels) qui enveloppe un PNG
//! tel quel (accepté depuis Windows Vista) ; le pictogramme de secours est un bitmap 32 bits classique.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use studio_core::scene::{is_valid_scene_id, Scene};

/// Schéma des adresses : `streamlight://scene/<id>`.
pub const SCHEME: &str = "streamlight";
const HOST: &str = "scene";
/// Sous-dossier des icônes, dans le dossier des raccourcis (le nom commençant par un point, l'explorateur ne le met pas en avant).
const ICON_DIR: &str = ".icones";
/// Longueur maximale d'un nom de fichier sans l'extension, en caractères.
const MAX_NAME_CHARS: usize = 100;

/// Adresse d'une scène.
pub fn scene_url(id: &str) -> String {
    format!("{SCHEME}://{HOST}/{id}")
}

/// Identifiant d'une adresse `streamlight://scene/<id>` ; `None` pour tout le reste (autre schéma, autre hôte,
/// chemin en plus, paramètres, identifiant mal formé). Le schéma s'écrit sans tenir compte de la casse et une
/// barre finale (ajoutée par certains systèmes) est tolérée.
pub fn parse_scene_url(url: &str) -> Option<String> {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case(SCHEME) {
        return None;
    }
    let path = rest.strip_prefix(HOST)?.strip_prefix('/')?;
    let id = path.strip_suffix('/').unwrap_or(path);
    is_valid_scene_id(id).then(|| id.to_string())
}

const CHAT_HOST: &str = "tchat";
/// Nom de l'icône du tchat, dans le sous-dossier des icônes (sans l'extension) ; jamais un identifiant de scène généré.
const CHAT_ICON: &str = "tchat";
/// Nom de base du fichier du tchat.
const CHAT_FILE: &str = "Tchat";

/// Adresse de la touche du tchat : `streamlight://tchat`.
pub fn chat_url() -> String {
    format!("{SCHEME}://{CHAT_HOST}")
}

/// Vrai pour `streamlight://tchat` exactement (schéma sans tenir compte de la casse, une barre finale tolérée) ;
/// tout le reste est refusé.
pub fn parse_chat_url(url: &str) -> bool {
    let Some((scheme, rest)) = url.trim().split_once("://") else { return false };
    scheme.eq_ignore_ascii_case(SCHEME) && (rest == CHAT_HOST || rest.strip_suffix('/') == Some(CHAT_HOST))
}

/// Vrai si un argument de la ligne de commande est l'adresse du tchat.
pub fn chat_url_in_args(args: &[String]) -> bool {
    args.iter().any(|a| parse_chat_url(a))
}

/// Contenu du fichier `Tchat.url` (fins de ligne Windows).
pub fn chat_url_file_content(icon: &Path) -> String {
    format!("[InternetShortcut]\r\nURL={}\r\nIconIndex=0\r\nIconFile={}\r\n", chat_url(), icon.display())
}

/// Premier argument de la ligne de commande qui est une adresse de scène valide.
pub fn scene_url_in_args(args: &[String]) -> Option<String> {
    args.iter().find_map(|a| parse_scene_url(a))
}

/// Nom de fichier sûr sous Windows pour un nom de scène : caractères interdits et de contrôle remplacés par
/// `_`, espaces et points de fin retirés, noms réservés (CON, NUL, COM1...) suffixés par `_`, 100 caractères au plus.
pub fn sanitize_file_name(name: &str) -> String {
    let mapped: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let mut out: String = mapped.trim().chars().take(MAX_NAME_CHARS).collect();
    out = out.trim_end_matches(|c: char| c == '.' || c.is_whitespace()).to_string();
    if out.is_empty() {
        return "Scène".into();
    }
    let stem = out.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit() && stem.as_bytes()[3] != b'0');
    if reserved {
        out.push('_');
    }
    out
}

/// Contenu d'un fichier `.url` (fins de ligne Windows).
pub fn url_file_content(id: &str, icon: &Path) -> String {
    format!("[InternetShortcut]\r\nURL={}\r\nIconIndex=0\r\nIconFile={}\r\n", scene_url(id), icon.display())
}

/// Conteneur ICO d'une seule image qui enveloppe le PNG tel quel. `None` si ce n'est pas un PNG ou si son
/// côté dépasse 256 pixels.
pub fn ico_from_png(png: &[u8]) -> Option<Vec<u8>> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if png.len() < 24 || png[..8] != SIGNATURE || &png[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(png[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(png[20..24].try_into().ok()?);
    if !(1..=256).contains(&w) || !(1..=256).contains(&h) {
        return None;
    }
    // 256 s'écrit 0 dans l'entrée.
    Some(ico_container(w as u8, h as u8, png))
}

fn ico_container(w: u8, h: u8, image: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(22 + image.len());
    v.extend_from_slice(&[0, 0, 1, 0, 1, 0]); // ICONDIR : réservé, type icône, une image
    v.extend_from_slice(&[w, h, 0, 0]); // largeur, hauteur, couleurs, réservé
    v.extend_from_slice(&1u16.to_le_bytes()); // plans
    v.extend_from_slice(&32u16.to_le_bytes()); // bits par pixel
    v.extend_from_slice(&(image.len() as u32).to_le_bytes());
    v.extend_from_slice(&22u32.to_le_bytes()); // l'image suit les 6 + 16 octets d'en-tête
    v.extend_from_slice(image);
    v
}

/// Bitmap 32 bits de 256 x 256 (de bas en haut) suivi du masque ET (nul : l'alpha fait foi), en conteneur ICO ;
/// `color(x, y)` donne le (r, g, b) du pixel.
fn dib_ico(color: impl Fn(i32, i32) -> (u8, u8, u8)) -> Vec<u8> {
    const N: i32 = 256;
    let mut dib = Vec::with_capacity(40 + (N * N * 4 + N * 32) as usize);
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&N.to_le_bytes());
    dib.extend_from_slice(&(2 * N).to_le_bytes()); // hauteur de l'image et du masque
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    dib.extend_from_slice(&[0u8; 24]); // compression, tailles, résolutions, palette
    for y in (0..N).rev() {
        for x in 0..N {
            let (r, g, b) = color(x, y);
            dib.extend_from_slice(&[b, g, r, 255]);
        }
    }
    dib.extend_from_slice(&vec![0u8; (N * 32) as usize]);
    ico_container(0, 0, &dib)
}

/// Pictogramme de secours (une scène sans vignette) : disque violet et triangle blanc sur fond sombre,
/// 256 x 256, bitmap 32 bits de bas en haut suivi du masque ET (nul : l'alpha fait foi).
pub fn pictogram_ico() -> Vec<u8> {
    dib_ico(|x, y| {
        let (dx, dy) = (x - 128, y - 128);
        let in_disc = dx * dx + dy * dy <= 110 * 110;
        // Triangle (104,84) (104,172) (176,128) : à droite de x = 104 et sous les deux arêtes.
        let in_triangle = x >= 104 && (y - 128).abs() * 72 <= (176 - x) * 44;
        if in_triangle {
            (255, 255, 255)
        } else if in_disc {
            (0x7c, 0x5c, 0xff)
        } else {
            (0x1e, 0x22, 0x30)
        }
    })
}

/// Pictogramme de secours du tchat : bulle blanche à queue sur le disque violet, même fond que celui des scènes.
pub fn chat_pictogram_ico() -> Vec<u8> {
    dib_ico(|x, y| {
        let (dx, dy) = (x - 128, y - 128);
        let in_disc = dx * dx + dy * dy <= 110 * 110;
        // Bulle : rectangle (70..186, 84..160) aux coins arrondis de 26 pixels.
        let (cx, cy) = (x.clamp(96, 160), y.clamp(110, 134));
        let in_bubble = (70..186).contains(&x) && (84..160).contains(&y) && (x - cx).pow(2) + (y - cy).pow(2) <= 26 * 26;
        // Queue : triangle (92,150) (92,190) (130,150), sous le bord bas de la bulle.
        let in_tail = (92..=130).contains(&x) && (150..=190).contains(&y) && (y - 150) * 38 <= (130 - x) * 40;
        if in_bubble || in_tail {
            (255, 255, 255)
        } else if in_disc {
            (0x7c, 0x5c, 0xff)
        } else {
            (0x1e, 0x22, 0x30)
        }
    })
}

/// Le dossier des raccourcis : synchronisé avec la liste des scènes, jamais plus.
#[derive(Debug, Clone)]
pub struct Shortcuts {
    dir: PathBuf,
}

impl Shortcuts {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn icon_path(&self, id: &str) -> PathBuf {
        self.dir.join(ICON_DIR).join(format!("{id}.ico"))
    }

    /// Enregistre l'icône d'une scène à partir d'un PNG (sa vignette).
    pub fn set_icon_png(&self, id: &str, png: &[u8]) -> Result<(), String> {
        if !is_valid_scene_id(id) {
            return Err("Identifiant de scène invalide.".into());
        }
        let ico = ico_from_png(png).ok_or("L'image de la vignette n'est pas un PNG de 256 pixels au plus.")?;
        fs::create_dir_all(self.dir.join(ICON_DIR)).map_err(|e| e.to_string())?;
        fs::write(self.icon_path(id), ico).map_err(|e| e.to_string())
    }

    fn chat_icon_path(&self) -> PathBuf {
        self.dir.join(ICON_DIR).join(format!("{CHAT_ICON}.ico"))
    }

    /// Enregistre l'icône du tchat à partir d'un PNG (sa bulle).
    pub fn set_chat_icon_png(&self, png: &[u8]) -> Result<(), String> {
        let ico = ico_from_png(png).ok_or("L'image de l'icône n'est pas un PNG de 256 pixels au plus.")?;
        fs::create_dir_all(self.dir.join(ICON_DIR)).map_err(|e| e.to_string())?;
        fs::write(self.chat_icon_path(), ico).map_err(|e| e.to_string())
    }

    /// Écrit (ou met à jour) `Tchat.url` et rend son chemin. L'icône de bulle de secours n'est écrite que si aucune
    /// icône n'existe. Un fichier du même nom qui n'est pas le nôtre (la scène « Tchat » par exemple) n'est jamais
    /// écrasé : le raccourci prend « Tchat (2).url ».
    pub fn chat_shortcut(&self) -> Result<PathBuf, String> {
        let err = |e: std::io::Error| e.to_string();
        fs::create_dir_all(self.dir.join(ICON_DIR)).map_err(err)?;
        let icon = self.chat_icon_path();
        if !icon.is_file() {
            fs::write(&icon, chat_pictogram_ico()).map_err(err)?;
        }
        let mut n = 1;
        let path = loop {
            let file = if n == 1 { format!("{CHAT_FILE}.url") } else { format!("{CHAT_FILE} ({n}).url") };
            let candidate = self.dir.join(file);
            let ours = fs::read_to_string(&candidate).ok().is_some_and(|t| t.trim_start_matches('\u{feff}').lines().any(|l| l.trim().strip_prefix("URL=").is_some_and(parse_chat_url)));
            if !candidate.exists() || ours {
                break candidate;
            }
            n += 1;
        };
        let content = chat_url_file_content(&icon);
        if fs::read_to_string(&path).ok().as_deref() != Some(content.as_str()) {
            fs::write(&path, content).map_err(err)?;
        }
        Ok(path)
    }

    /// Met le dossier à jour et rend le raccourci courant de chaque scène (par identifiant).
    ///
    /// - une scène nouvelle ou renommée reçoit un fichier au nom de la scène ; l'ancien nom, lui, est gardé
    ///   (le bouton déjà posé sur le Stream Deck continue de marcher) ;
    /// - une scène supprimée perd tous ses raccourcis et son icône ;
    /// - les noms sont assainis, les homonymes reçoivent « (2) », « (3)... » (casse ignorée, comme Windows) ;
    /// - un fichier qui n'est pas un raccourci de scène n'est jamais touché ni écrasé.
    pub fn sync(&self, scenes: &[Scene]) -> Result<HashMap<String, PathBuf>, String> {
        let err = |e: std::io::Error| e.to_string();
        fs::create_dir_all(self.dir.join(ICON_DIR)).map_err(err)?;
        let known: HashSet<&str> = scenes.iter().map(|s| s.id.as_str()).collect();

        // Fichiers présents : nom (casse ignorée) -> identifiant de scène, ou `None` si ce n'est pas à nous.
        let mut owners: HashMap<String, Option<String>> = HashMap::new();
        for entry in fs::read_dir(&self.dir).map_err(err)?.filter_map(Result::ok) {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file = entry.file_name().to_string_lossy().into_owned();
            let key = file.to_lowercase();
            let id = if key.ends_with(".url") { fs::read_to_string(&path).ok().and_then(|t| scene_id_of(&t)) } else { None };
            match id {
                Some(id) if !known.contains(id.as_str()) => {
                    let _ = fs::remove_file(&path);
                }
                other => {
                    owners.insert(key, other);
                }
            }
        }
        // Icônes de scènes disparues.
        if let Ok(rd) = fs::read_dir(self.dir.join(ICON_DIR)) {
            for entry in rd.filter_map(Result::ok) {
                let file = entry.file_name().to_string_lossy().into_owned();
                if let Some(id) = file.strip_suffix(".ico") {
                    if id != CHAT_ICON && !known.contains(id) {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }

        let mut paths = HashMap::new();
        for scene in scenes {
            if !is_valid_scene_id(&scene.id) {
                continue;
            }
            let icon = self.icon_path(&scene.id);
            if !icon.is_file() {
                fs::write(&icon, pictogram_ico()).map_err(err)?;
            }
            let base = sanitize_file_name(&scene.name);
            let mut n = 1;
            let file = loop {
                let candidate = if n == 1 { format!("{base}.url") } else { format!("{base} ({n}).url") };
                match owners.get(&candidate.to_lowercase()) {
                    None => break candidate,
                    Some(Some(owner)) if *owner == scene.id => break candidate,
                    Some(_) => n += 1,
                }
            };
            let path = self.dir.join(&file);
            let content = url_file_content(&scene.id, &icon);
            if fs::read_to_string(&path).ok().as_deref() != Some(content.as_str()) {
                fs::write(&path, content).map_err(err)?;
            }
            owners.insert(file.to_lowercase(), Some(scene.id.clone()));
            paths.insert(scene.id.clone(), path);
        }
        Ok(paths)
    }
}

/// Identifiant de scène d'un fichier `.url` (ligne `URL=`), s'il pointe une scène.
fn scene_id_of(text: &str) -> Option<String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .find_map(|l| l.trim().strip_prefix("URL="))
        .and_then(parse_scene_url)
}
