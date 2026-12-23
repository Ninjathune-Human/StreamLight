//! Dossiers des profils : chaque profil a ses fichiers de réglages dans `profils/<id>/`, sous le dossier de données.
//!
//! Le dossier porte l'identifiant du profil, jamais son nom. Les fichiers de la racine servent de modèle à la
//! migration : ils ne sont ni modifiés ni supprimés.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::profiles::{Profile, ProfileBook};

/// Fichiers propres à un profil.
pub const PROFILE_FILES: [&str; 6] =
    ["scenes.json", "webcam.json", "image-webcam.json", "tchat.json", "alertes.json", "enchainement.json"];

const PROFILES_DIR: &str = "profils";
/// Nom du profil créé quand il n'en existe aucun.
const DEFAULT_PROFILE_NAME: &str = "Mon profil";
/// Nouveaux essais d'un renommage refusé pour une raison passagère (sous Windows, un antivirus ou l'indexation qui
/// tient le dossier ouvert), à intervalle fixe.
const RENAME_RETRIES: u32 = 5;
const RENAME_PAUSE: Duration = Duration::from_millis(100);

/// Identifiant utilisable comme nom de dossier : non vide, lettres ASCII, chiffres, `-` ou `_` seulement.
fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Refuse un identifiant qui ferait sortir de `profils/`, avant toute écriture ou suppression.
fn check_id(id: &str) -> io::Result<()> {
    if safe_id(id) {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidInput, "identifiant de profil invalide"))
    }
}

/// Dossier du profil `id` : `<data_dir>/profils/<id>`. Simple jonction : ne rien écrire ni supprimer à ce chemin
/// sans avoir vérifié l'identifiant.
pub fn profile_dir(data_dir: &Path, id: &str) -> PathBuf {
    data_dir.join(PROFILES_DIR).join(id)
}

/// Garantit un profil actif et un dossier par profil. Sans profil, « Mon profil » est créé ; un identifiant qui ne
/// peut pas nommer un dossier est remplacé (l'actif suit) ; sans actif connu, le premier le devient. Un profil sans
/// dossier reçoit une copie des fichiers de la racine ; un dossier existant n'est pas touché. Tout ou rien : en cas
/// d'échec, les dossiers créés par cet appel sont retirés et l'erreur est rendue, le lancement suivant recopie donc
/// la racine à jour. Rend vrai si `book` a changé (à enregistrer par l'appelant, même en cas d'échec).
pub fn ensure_profile_dirs(data_dir: &Path, book: &mut ProfileBook) -> io::Result<bool> {
    ensure_with(data_dir, book, &mut |from, to| std::fs::rename(from, to))
}

/// Renommage d'un dossier (celui du système, ou un faux dans les tests).
type Rename<'a> = &'a mut dyn FnMut(&Path, &Path) -> io::Result<()>;

/// `ensure_profile_dirs`, avec le renommage donné.
fn ensure_with(data_dir: &Path, book: &mut ProfileBook, rename: Rename<'_>) -> io::Result<bool> {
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
    for i in 0..book.profiles.len() {
        if !safe_id(&book.profiles[i].id) {
            let id = book.new_id();
            let old = std::mem::replace(&mut book.profiles[i].id, id.clone());
            if book.active.as_deref() == Some(old.as_str()) {
                book.active = Some(id);
            }
            changed = true;
        }
    }
    if book.active_profile().is_none() {
        book.active = book.profiles.first().map(|p| p.id.clone());
        changed = true;
    }
    // Copies de la racine faites par cet appel : les seules à retirer si un autre profil échoue.
    let mut created: Vec<PathBuf> = Vec::new();
    for p in &book.profiles {
        if let Err(e) = prepare_dir(data_dir, &p.id, rename, &mut created) {
            for d in &created {
                let _ = remove_dir(d);
            }
            return Err(e);
        }
    }
    Ok(changed)
}

/// Dossier du profil `id` : un dossier déjà là sert tel quel ; une place libre reçoit une copie de la racine (notée
/// dans `created`). Une place occupée par autre chose, ou illisible, est prise : jamais touchée, et la préparation
/// échoue.
fn prepare_dir(data_dir: &Path, id: &str, rename: Rename<'_>, created: &mut Vec<PathBuf>) -> io::Result<()> {
    let dir = profile_dir(data_dir, id);
    match std::fs::symlink_metadata(&dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            install_copy(data_dir, data_dir, id, rename)?;
            created.push(dir);
            Ok(())
        }
        Ok(_) if dir.is_dir() => Ok(()),
        Ok(_) => Err(taken()),
        Err(e) => Err(e),
    }
}

fn taken() -> io::Error {
    io::Error::new(io::ErrorKind::AlreadyExists, "la place du dossier du profil est déjà prise")
}

/// Une place est libre seulement si le système dit qu'il n'y a rien (`NotFound`) ; tout le reste la dit prise.
fn ensure_free(path: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Ok(_) => Err(taken()),
        Err(e) => Err(e),
    }
}

/// Copie les fichiers du profil `from` vers le profil `to`. Échoue si le dossier de `from` n'existe pas.
pub fn copy_profile_dir(data_dir: &Path, from: &str, to: &str) -> io::Result<()> {
    check_id(from)?;
    check_id(to)?;
    let source = profile_dir(data_dir, from);
    if !source.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "dossier du profil introuvable"));
    }
    install_copy(data_dir, &source, to, &mut |from, to| std::fs::rename(from, to))
}

/// Crée le dossier vide du profil `id`. Échoue si quoi que ce soit est déjà à cet endroit : rien n'est effacé.
pub fn create_profile_dir(data_dir: &Path, id: &str) -> io::Result<()> {
    check_id(id)?;
    std::fs::create_dir_all(data_dir.join(PROFILES_DIR))?;
    std::fs::create_dir(profile_dir(data_dir, id))
}

/// Supprime le dossier du profil `id` ; absent, il n'y a rien à faire.
pub fn remove_profile_dir(data_dir: &Path, id: &str) -> io::Result<()> {
    check_id(id)?;
    remove_dir(&profile_dir(data_dir, id))
}

fn remove_dir(dir: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Copie les fichiers de profil présents dans `source` vers `profils/<id>.tmp`, puis renomme en `profils/<id>` :
/// le dossier d'un profil n'existe jamais à moitié rempli. Seulement vers une place libre : si `profils/<id>` est
/// déjà là, erreur `AlreadyExists` et rien n'est supprimé, sauf le `.tmp` laissé par une copie interrompue. En cas
/// d'échec, le `.tmp` est retiré.
fn install_copy(data_dir: &Path, source: &Path, id: &str, rename: Rename<'_>) -> io::Result<()> {
    ensure_free(&profile_dir(data_dir, id))?;
    let tmp = data_dir.join(PROFILES_DIR).join(format!("{id}.tmp"));
    remove_dir(&tmp)?;
    std::fs::create_dir_all(&tmp)?;
    let result = fill_and_rename(data_dir, source, id, &tmp, rename);
    if result.is_err() {
        let _ = remove_dir(&tmp);
    }
    result
}

fn fill_and_rename(data_dir: &Path, source: &Path, id: &str, tmp: &Path, rename: Rename<'_>) -> io::Result<()> {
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
    let target = profile_dir(data_dir, id);
    ensure_free(&target)?;
    rename_retrying(rename, tmp, &target)
}

/// Renomme, avec jusqu'à `RENAME_RETRIES` nouveaux essais sur une erreur d'accès ou une autre erreur passagère.
/// Jamais sur une demande invalide, une source absente ou une cible déjà là : réessayer n'y changerait rien.
fn rename_retrying(rename: Rename<'_>, from: &Path, to: &Path) -> io::Result<()> {
    let mut retries = 0;
    loop {
        match rename(from, to) {
            Err(e) if retries < RENAME_RETRIES && !lasting(&e) => {
                retries += 1;
                std::thread::sleep(RENAME_PAUSE);
            }
            other => return other,
        }
    }
}

/// Erreur durable. Les autres (accès refusé, partage refusé sous Windows…) peuvent passer d'un instant à l'autre.
fn lasting(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::InvalidInput | io::ErrorKind::NotFound | io::ErrorKind::AlreadyExists)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// Dossier de données temporaire, supprimé à la fin du test (même en échec).
    struct Temp(PathBuf);

    impl Temp {
        fn new(nom: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("obs-leger-profile-dirs-unite-{nom}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn livre(ids: &[&str]) -> ProfileBook {
        ProfileBook {
            active: ids.first().map(|id| id.to_string()),
            profiles: ids
                .iter()
                .map(|id| Profile { id: id.to_string(), name: format!("Profil {id}"), title: String::new(), category: None, tags: Vec::new() })
                .collect(),
        }
    }

    fn lire(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn un_renommage_refuse_deux_fois_puis_permis_aboutit() {
        let t = Temp::new("reessai");
        std::fs::write(t.0.join("scenes.json"), "A").unwrap();
        let refus = Cell::new(0);
        let mut rename = |from: &Path, to: &Path| {
            if refus.get() < 2 {
                refus.set(refus.get() + 1);
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            std::fs::rename(from, to)
        };

        ensure_with(&t.0, &mut livre(&["p1"]), &mut rename).unwrap();

        assert_eq!(refus.get(), 2);
        assert_eq!(lire(&profile_dir(&t.0, "p1").join("scenes.json")), "A");
        assert!(!t.0.join("profils").join("p1.tmp").exists());
    }

    #[test]
    fn une_demande_invalide_n_est_pas_reessayee_et_un_refus_persistant_l_est_cinq_fois() {
        for (kind, essais) in [(io::ErrorKind::InvalidInput, 1), (io::ErrorKind::PermissionDenied, 6)] {
            let t = Temp::new("refus");
            let appels = Cell::new(0);
            let mut rename = |_: &Path, _: &Path| {
                appels.set(appels.get() + 1);
                Err(io::Error::from(kind))
            };
            assert_eq!(ensure_with(&t.0, &mut livre(&["p1"]), &mut rename).unwrap_err().kind(), kind);
            assert_eq!(appels.get(), essais, "{kind:?}");
        }
    }

    /// Tout ou rien : un échec au milieu retire les dossiers que la tentative a créés (le lancement suivant recopie
    /// la racine à jour), jamais un dossier qui était déjà là.
    #[test]
    fn un_echec_au_milieu_retire_seulement_les_dossiers_crees_par_la_tentative() {
        let t = Temp::new("tout-ou-rien");
        std::fs::write(t.0.join("scenes.json"), "A").unwrap();
        std::fs::create_dir_all(profile_dir(&t.0, "p2")).unwrap();
        std::fs::write(profile_dir(&t.0, "p2").join("scenes.json"), "B").unwrap();
        let mut rename = |from: &Path, to: &Path| {
            if to.ends_with("p3") {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            std::fs::rename(from, to)
        };

        assert!(ensure_with(&t.0, &mut livre(&["p1", "p2", "p3", "p4"]), &mut rename).is_err());

        let mut restes: Vec<String> =
            std::fs::read_dir(t.0.join("profils")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        restes.sort();
        assert_eq!(restes, ["p2"]);
        assert_eq!(lire(&profile_dir(&t.0, "p2").join("scenes.json")), "B");
        assert_eq!(lire(&t.0.join("scenes.json")), "A");
    }
}
