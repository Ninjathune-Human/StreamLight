//! Enregistrement des scènes dans un fichier JSON voisin de la configuration.
//!
//! Format : `{"version": 2, "scenes": [SceneDto...]}` (la version 1 est migrée : voir `migrate_v1_to_v2`). L'écriture est atomique (fichier
//! temporaire voisin, synchronisation, renommage), comme `Config::save_to`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};
use studio_core::config::Config;
use studio_core::scene::{default_scenes, ensure_ids, migrate_v1_to_v2, Scene};

use crate::dto::validate_scene_list;
use crate::dto_style::StyledSceneDto;
use crate::error::CommandError;

static TMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Taille maximale acceptée pour le fichier de scènes (au-delà : fichier jugé illisible).
const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
const FORMAT_VERSION: u32 = 2;

#[derive(Serialize, Deserialize)]
struct FileFormat {
    version: u32,
    /// Chaque scène porte, en plus, le style de ses textes (`styles`, facultatif : absent des anciens fichiers).
    scenes: Vec<StyledSceneDto>,
}

/// Résultat du chargement : les scènes à utiliser et, le cas échéant, un avertissement affichable.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub scenes: Vec<Scene>,
    pub warning: Option<String>,
    /// Vrai si un fichier de version 1 vient d'être migré en mémoire (l'appelant le réécrit).
    pub migrated: bool,
    /// Vrai si des identifiants de scène ont été attribués à la lecture (l'appelant réécrit le fichier).
    pub ids_added: bool,
}

/// Nouvel identifiant de scène : 12 caractères hexadécimaux tirés de l'heure, du processus et d'un compteur
/// (suffisant : l'unicité est de toute façon vérifiée par `ensure_ids`).
pub fn new_scene_id() -> String {
    use sha2::{Digest, Sha256};
    let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let digest = Sha256::digest(format!("{nanos}-{}-{n}", std::process::id()).as_bytes());
    digest.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

/// `<dossier de configuration>/obs-leger/scenes.json`, à côté de `config.json`.
pub fn default_scenes_path() -> Option<PathBuf> {
    Config::default_path().map(|p| p.with_file_name("scenes.json"))
}

fn fallback(warning: &str) -> Loaded {
    Loaded { scenes: default_scenes(), warning: Some(warning.to_string()), migrated: false, ids_added: false }
}

const ACCESS_WARNING: &str =
    "Le fichier des scènes n'a pas pu être lu : les scènes par défaut sont utilisées, le fichier est conservé.";
const CORRUPT_WARNING: &str =
    "Le fichier des scènes était illisible : les scènes par défaut ont été rétablies.";

/// Pourquoi la lecture a échoué : une erreur d'accès (peut être passagère, le fichier reste en
/// place) ou un contenu inutilisable (le fichier est mis de côté).
enum ReadError {
    Io,
    Corrupt,
}

fn corrupt<E>(_: E) -> ReadError {
    ReadError::Corrupt
}

/// Scènes lues et vrai si elles viennent d'un fichier de version 1 (migré).
fn read(path: &Path) -> Result<(Vec<Scene>, bool, bool), ReadError> {
    let meta = fs::metadata(path).map_err(|_| ReadError::Io)?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(ReadError::Corrupt);
    }
    let text = fs::read_to_string(path).map_err(|e| match e.kind() {
        // Contenu non UTF-8 : le fichier lui-même est mauvais.
        std::io::ErrorKind::InvalidData => ReadError::Corrupt,
        _ => ReadError::Io,
    })?;
    let file: FileFormat = serde_json::from_str(&text).map_err(corrupt)?;
    if file.version != FORMAT_VERSION && file.version != 1 {
        return Err(ReadError::Corrupt);
    }
    let from_v1 = file.version == 1;
    let mut scenes = file
        .scenes
        .into_iter()
        .map(StyledSceneDto::into_scene)
        .collect::<Result<Vec<_>, _>>()
        .map_err(corrupt)?;
    validate_scene_list(&scenes).map_err(corrupt)?;
    if from_v1 {
        migrate_v1_to_v2(&mut scenes);
    }
    let ids_added = ensure_ids(&mut scenes, new_scene_id);
    Ok((scenes, from_v1, ids_added))
}

/// Nom de sauvegarde `<fichier>.illisible-<secondes Unix>` (suffixe numérique si déjà pris) :
/// une seconde corruption n'écrase jamais la première.
pub(crate) fn backup_path(path: &Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut n = 0u32;
    loop {
        let suffix = if n == 0 { String::new() } else { format!("-{n}") };
        let candidate = path.with_file_name(format!("{name}.illisible-{secs}{suffix}"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

/// Scènes d'un fichier qu'on ne fait que consulter : rien n'est écrit ni mis de côté ; illisible ou absent, aucune scène.
pub(crate) fn peek_scenes(path: &Path) -> Vec<Scene> {
    read(path).map(|(scenes, ..)| scenes).unwrap_or_default()
}

/// Lit les scènes. Fichier absent : scènes par défaut sans avertissement (premier lancement).
/// Contenu inutilisable : défauts avec avertissement, l'ancien fichier est mis de côté
/// (`.illisible-<horodatage>`) sans jamais être supprimé. Erreur d'accès : défauts avec
/// avertissement, le fichier n'est pas touché.
pub fn load_scenes(path: &Path) -> Loaded {
    match fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Loaded { scenes: default_scenes(), warning: None, migrated: false, ids_added: false }
        }
        Err(_) => return fallback(ACCESS_WARNING),
        Ok(_) => {}
    }
    match read(path) {
        Ok((scenes, migrated, ids_added)) => {
            if migrated {
                // L'ancien fichier est gardé tel quel avant la première réécriture en version 2.
                let _ = fs::copy(path, path.with_file_name("scenes.json.avant-v2"));
            }
            Loaded { scenes, warning: None, migrated, ids_added }
        }
        Err(ReadError::Io) => fallback(ACCESS_WARNING),
        Err(ReadError::Corrupt) => {
            let _ = fs::rename(path, backup_path(path));
            fallback(CORRUPT_WARNING)
        }
    }
}

fn save_error() -> CommandError {
    CommandError::new("enregistrement", "Impossible d'enregistrer les scènes sur le disque.")
}

/// Écrit les scènes de façon atomique et crée les dossiers parents.
pub fn save_scenes(path: &Path, scenes: &[Scene]) -> Result<(), CommandError> {
    let file = FileFormat { version: FORMAT_VERSION, scenes: scenes.iter().map(StyledSceneDto::from).collect() };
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
