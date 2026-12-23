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
    /// Lu, mais des profils y ont été écartés (nom trop long, identifiant vide ou répété…) : renommé, le livre des
    /// profils lisibles est à réécrire tout de suite.
    PartlySetAside,
    /// Illisible et impossible à renommer : rien ne doit l'écraser pendant la séance.
    Protected,
}

/// Nombre de profils écrits dans le fichier, avant le tri de `ProfileBook::load` ; `None` : absent ou illisible.
fn written_profiles(path: &Path) -> Option<usize> {
    if std::fs::metadata(path).ok()?.len() > MAX_BOOK_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice::<ProfileBook>(&bytes).ok().map(|book| book.profiles.len())
}

/// Lit le livre. Le fichier est mis de côté par `rename` quand le livre est vide alors que le fichier ne l'est pas
/// (lecture impossible, JSON invalide, trop gros, aucun profil retenu), ou quand la lecture a écarté un profil écrit :
/// rien de ce qu'il contient n'est perdu.
pub(super) fn open_book(path: &Path, rename: impl FnOnce(&Path, &Path) -> io::Result<()>) -> (ProfileBook, BookFile) {
    let book = ProfileBook::load(path);
    let written = written_profiles(path);
    let absent = matches!(std::fs::metadata(path), Err(e) if e.kind() == io::ErrorKind::NotFound);
    let state = match (book.profiles.len(), written) {
        (0, _) if absent || written == Some(0) => return (book, BookFile::Usable),
        (0, _) => BookFile::SetAside,
        (kept, Some(n)) if n > kept => BookFile::PartlySetAside,
        _ => return (book, BookFile::Usable),
    };
    match rename(path, &crate::persist::backup_path(path)) {
        Ok(()) => {
            studio_engine::diag::warn(if state == BookFile::SetAside {
                "profils : fichier illisible, mis de côté"
            } else {
                "profils : profils illisibles écartés, fichier mis de côté"
            });
            (book, state)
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
