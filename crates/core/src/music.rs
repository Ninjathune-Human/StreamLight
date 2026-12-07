//! Musiques des scènes d'attente : fichiers déposés par l'utilisateur dans `%APPDATA%\obs-leger\musiques\`.
//! Rien n'est livré avec l'application. Ce module contrôle les noms et parcourt le dossier ; il ne lit pas l'audio.

use std::path::Path;

use crate::theme::is_plain_file_name;

/// Extensions acceptées (comparées sans tenir compte de la casse).
pub const EXTENSIONS: [&str; 5] = ["wav", "mp3", "ogg", "flac", "m4a"];
/// Poids maximal d'un fichier de musique : 200 Mio.
pub const MAX_MUSIC_BYTES: u64 = 200 * 1024 * 1024;

/// Vrai si le nom se termine par une extension acceptée (et n'est pas qu'une extension).
pub fn has_music_extension(name: &str) -> bool {
    match name.rsplit_once('.') {
        Some((stem, ext)) => !stem.is_empty() && EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()),
        None => false,
    }
}

/// Nom de musique valable : nom de fichier simple (jamais de séparateur ni de `..`) à extension acceptée.
pub fn is_valid_music_name(name: &str) -> bool {
    is_plain_file_name(name) && has_music_extension(name)
}

/// Fichiers de musique d'un dossier, triés sans tenir compte de la casse. Un fichier au nom non simple, d'une autre
/// extension ou de plus de 200 Mio est ignoré et décrit dans `log` ; un dossier absent donne une liste vide.
pub fn scan_music(dir: &Path, log: &mut Vec<String>) -> Vec<String> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for entry in read.filter_map(Result::ok) {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_plain_file_name(&name) {
            log.push(format!("musique « {name} » ignorée : nom de fichier refusé"));
        } else if !has_music_extension(&name) {
            log.push(format!("musique « {name} » ignorée : extension non prise en charge (wav, mp3, ogg, flac, m4a)"));
        } else if entry.metadata().map(|m| m.len() > MAX_MUSIC_BYTES).unwrap_or(true) {
            log.push(format!("musique « {name} » ignorée : fichier trop lourd (200 Mio au plus) ou illisible"));
        } else {
            names.push(name);
        }
    }
    names.sort_by_key(|n| n.to_lowercase());
    names
}
