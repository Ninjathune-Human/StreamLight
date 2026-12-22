//! Dossiers des profils : chaque profil a ses fichiers de réglages dans `profils/<id>/`, sous le dossier de données.
//!
//! Le dossier porte l'identifiant du profil, jamais son nom. Les fichiers de la racine servent de modèle à la
//! migration : ils ne sont ni modifiés ni supprimés.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::profiles::{Profile, ProfileBook};

/// Fichiers propres à un profil.
pub const PROFILE_FILES: [&str; 6] =
    ["scenes.json", "webcam.json", "image-webcam.json", "tchat.json", "alertes.json", "enchainement.json"];

const PROFILES_DIR: &str = "profils";
/// Nom du profil créé quand il n'en existe aucun.
const DEFAULT_PROFILE_NAME: &str = "Mon profil";

/// Dossier du profil `id` : `<data_dir>/profils/<id>`.
pub fn profile_dir(data_dir: &Path, id: &str) -> PathBuf {
    data_dir.join(PROFILES_DIR).join(id)
}

/// Garantit un profil actif et un dossier par profil. Sans profil, « Mon profil » est créé ; sans actif connu, le
/// premier le devient. Un profil sans dossier reçoit une copie des fichiers de la racine ; un dossier existant n'est
/// pas touché. Rend vrai si `book` a changé (à enregistrer par l'appelant).
pub fn ensure_profile_dirs(data_dir: &Path, book: &mut ProfileBook) -> io::Result<bool> {
    let mut changed = false;
    if book.profiles.is_empty() {
        book.profiles.push(Profile {
            id: book.new_id(),
            name: DEFAULT_PROFILE_NAME.to_string(),
            title: String::new(),
            category: None,
            tags: Vec::new(),
        });
        changed = true;
    }
    if book.active_profile().is_none() {
        book.active = book.profiles.first().map(|p| p.id.clone());
        changed = true;
    }
    for p in &book.profiles {
        if !profile_dir(data_dir, &p.id).is_dir() {
            install_copy(data_dir, data_dir, &p.id)?;
        }
    }
    Ok(changed)
}

/// Copie les fichiers du profil `from` vers le profil `to`. Échoue si le dossier de `from` n'existe pas.
pub fn copy_profile_dir(data_dir: &Path, from: &str, to: &str) -> io::Result<()> {
    let source = profile_dir(data_dir, from);
    if !source.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "dossier du profil introuvable"));
    }
    install_copy(data_dir, &source, to)
}

/// Crée le dossier vide du profil `id` (un reste laissé sous le même identifiant est effacé).
pub fn create_profile_dir(data_dir: &Path, id: &str) -> io::Result<()> {
    remove_profile_dir(data_dir, id)?;
    std::fs::create_dir_all(profile_dir(data_dir, id))
}

/// Supprime le dossier du profil `id` ; absent, il n'y a rien à faire.
pub fn remove_profile_dir(data_dir: &Path, id: &str) -> io::Result<()> {
    remove_dir(&profile_dir(data_dir, id))
}

fn remove_dir(dir: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Copie les fichiers de profil présents dans `source` vers `profils/<id>.tmp`, puis renomme en `profils/<id>` :
/// le dossier d'un profil n'existe jamais à moitié rempli.
fn install_copy(data_dir: &Path, source: &Path, id: &str) -> io::Result<()> {
    let tmp = data_dir.join(PROFILES_DIR).join(format!("{id}.tmp"));
    remove_dir(&tmp)?;
    std::fs::create_dir_all(&tmp)?;
    for name in PROFILE_FILES {
        let bytes = match std::fs::read(source.join(name)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        let mut f = std::fs::File::create(tmp.join(name))?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    remove_profile_dir(data_dir, id)?;
    std::fs::rename(&tmp, profile_dir(data_dir, id))
}
