//! Enregistrement des scènes dans un fichier JSON voisin de la configuration.
//!
//! Format : `{"version": 1, "scenes": [SceneDto...]}`. L'écriture est atomique (fichier
//! temporaire voisin, synchronisation, renommage), comme `Config::save_to`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};
use studio_core::config::Config;
use studio_core::scene::{default_scenes, Scene};

use crate::dto::{validate_scene_list, SceneDto};
use crate::error::CommandError;

static TMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Taille maximale acceptée pour le fichier de scènes (au-delà : fichier jugé illisible).
const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct FileFormat {
    version: u32,
    scenes: Vec<SceneDto>,
}

/// Résultat du chargement : les scènes à utiliser et, le cas échéant, un avertissement affichable.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub scenes: Vec<Scene>,
    pub warning: Option<String>,
}

/// `<dossier de configuration>/obs-leger/scenes.json`, à côté de `config.json`.
pub fn default_scenes_path() -> Option<PathBuf> {
    Config::default_path().map(|p| p.with_file_name("scenes.json"))
}

fn fallback(warning: &str) -> Loaded {
    Loaded { scenes: default_scenes(), warning: Some(warning.to_string()) }
}

const CORRUPT_WARNING: &str =
    "Le fichier des scènes était illisible : les scènes par défaut ont été rétablies.";

fn read(path: &Path) -> Result<Vec<Scene>, ()> {
    let meta = fs::metadata(path).map_err(|_| ())?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(());
    }
    let text = fs::read_to_string(path).map_err(|_| ())?;
    let file: FileFormat = serde_json::from_str(&text).map_err(|_| ())?;
    if file.version != FORMAT_VERSION {
        return Err(());
    }
    let scenes = file
        .scenes
        .into_iter()
        .map(SceneDto::into_scene)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ())?;
    validate_scene_list(&scenes).map_err(|_| ())?;
    Ok(scenes)
}

/// Lit les scènes. Fichier absent : scènes par défaut sans avertissement (premier lancement).
/// Fichier illisible : scènes par défaut avec avertissement ; l'ancien fichier est mis de côté
/// (`.illisible`) sans jamais être supprimé.
pub fn load_scenes(path: &Path) -> Loaded {
    match fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Loaded { scenes: default_scenes(), warning: None }
        }
        Err(_) => return fallback(CORRUPT_WARNING),
        Ok(_) => {}
    }
    match read(path) {
        Ok(scenes) => Loaded { scenes, warning: None },
        Err(()) => {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let _ = fs::rename(path, path.with_file_name(format!("{name}.illisible")));
            fallback(CORRUPT_WARNING)
        }
    }
}

fn save_error() -> CommandError {
    CommandError::new("enregistrement", "Impossible d'enregistrer les scènes sur le disque.")
}

/// Écrit les scènes de façon atomique et crée les dossiers parents.
pub fn save_scenes(path: &Path, scenes: &[Scene]) -> Result<(), CommandError> {
    let file = FileFormat { version: FORMAT_VERSION, scenes: scenes.iter().map(SceneDto::from).collect() };
    let json = serde_json::to_string_pretty(&file).map_err(|_| save_error())?;
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    fs::create_dir_all(&dir).map_err(|_| save_error())?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".{name}.{}.{n}.tmp", std::process::id()));
    let written = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(json.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
        return Err(save_error());
    }
    Ok(())
}

/// Fichier de scènes à un emplacement donné (injectable : les tests utilisent un dossier temporaire).
#[derive(Debug, Clone)]
pub struct SceneFile {
    path: PathBuf,
}

impl SceneFile {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Loaded {
        load_scenes(&self.path)
    }

    pub fn save(&self, scenes: &[Scene]) -> Result<(), CommandError> {
        save_scenes(&self.path, scenes)
    }
}
