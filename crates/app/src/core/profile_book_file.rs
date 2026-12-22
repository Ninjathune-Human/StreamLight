//! Ouverture de `profils.json` au démarrage : un fichier qui n'a pas pu être lu n'est jamais écrasé.

use std::io;
use std::path::Path;

use studio_core::profiles::ProfileBook;

/// Taille au-delà de laquelle `ProfileBook::load` juge le fichier illisible.
const MAX_BOOK_BYTES: u64 = 1024 * 1024;

/// Sort réservé à `profils.json`.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum BookFile {
    /// Absent ou bien lu : il peut être écrit.
    Usable,
    /// Illisible, renommé : un nouveau fichier peut être écrit.
    SetAside,
    /// Illisible et impossible à renommer : rien ne doit l'écraser pendant la séance.
    Protected,
}

/// Vrai si l'absence de profils est bien ce que dit le fichier : absent, ou lisible et sans aucun profil.
fn really_empty(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Err(e) => return e.kind() == io::ErrorKind::NotFound,
        Ok(m) if m.len() > MAX_BOOK_BYTES => return false,
        Ok(_) => {}
    }
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<ProfileBook>(&bytes).ok())
        .is_some_and(|book| book.profiles.is_empty())
}

/// Lit le livre. Vide alors que le fichier ne l'est pas (lecture impossible, JSON invalide, trop gros, aucun
/// profil retenu) : le fichier est mis de côté par `rename`.
pub(super) fn open_book(path: &Path, rename: impl FnOnce(&Path, &Path) -> io::Result<()>) -> (ProfileBook, BookFile) {
    let book = ProfileBook::load(path);
    if !book.profiles.is_empty() || really_empty(path) {
        return (book, BookFile::Usable);
    }
    match rename(path, &crate::persist::backup_path(path)) {
        Ok(()) => {
            studio_engine::diag::warn("profils : fichier illisible, mis de côté");
            (book, BookFile::SetAside)
        }
        Err(e) => {
            studio_engine::diag::warn(&format!("profils : fichier illisible et impossible à mettre de côté ({e}), il n'est pas réécrit"));
            (book, BookFile::Protected)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_fichier_illisible_qui_ne_peut_pas_etre_renomme_est_protege() {
        let dir = std::env::temp_dir().join(format!("obs-leger-app-livre-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profils.json");
        std::fs::write(&path, "{pas du json").unwrap();
        let (book, state) = open_book(&path, |_, _| Err(io::Error::from(io::ErrorKind::PermissionDenied)));
        assert_eq!(state, BookFile::Protected);
        assert!(book.profiles.is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{pas du json");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
