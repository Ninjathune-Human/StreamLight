//! Musiques des scènes d'attente : fichiers copiés depuis l'application dans `%APPDATA%\obs-leger\musiques\`.
//! Rien n'est livré avec l'application. Ce module contrôle les noms, copie et parcourt ; il ne lit pas l'audio.

use std::io;
use std::path::Path;

use crate::theme::{is_plain_file_name, MAX_NAME_BYTES};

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

/// Copie `source` dans le dossier des musiques et rend le nom obtenu. L'original n'est pas touché. Le même fichier déjà
/// présent n'est pas copié deux fois ; un autre fichier de même nom reçoit un numéro. L'erreur est la raison du refus.
pub fn add_music(dir: &Path, source: &Path) -> Result<String, String> {
    let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if !has_music_extension(&name) {
        return Err("format non pris en charge (wav, mp3, ogg, flac ou m4a)".into());
    }
    let size = std::fs::metadata(source).map_err(|_| "fichier illisible")?.len();
    if size > MAX_MUSIC_BYTES {
        return Err("fichier trop lourd (200 Mo au plus)".into());
    }
    std::fs::create_dir_all(dir).map_err(|_| "le dossier des musiques n'a pas pu être créé")?;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((&name, ""));
    for n in 1.. {
        let suffix = if n == 1 { format!(".{ext}") } else { format!(" ({n}).{ext}") };
        // Un nom trop long serait refusé par la liste : il est raccourci, l'extension reste.
        let candidate = format!("{}{suffix}", truncate(stem, MAX_NAME_BYTES - suffix.len()));
        let target = dir.join(&candidate);
        if target.exists() {
            if same_content(source, &target, size).unwrap_or(false) {
                return Ok(candidate);
            }
            continue;
        }
        // Copie sous un nom de travail puis renommage : une copie interrompue n'entre jamais dans la liste.
        let tmp = dir.join(format!(".ajout-{}.tmp", std::process::id()));
        if std::fs::copy(source, &tmp).and_then(|_| std::fs::rename(&tmp, &target)).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return Err("la copie a échoué".into());
        }
        return Ok(candidate);
    }
    unreachable!("la numérotation n'a pas de fin")
}

/// Début de `s`, d'au plus `max` octets, sans couper un caractère.
fn truncate(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn same_content(a: &Path, b: &Path, size: u64) -> io::Result<bool> {
    Ok(std::fs::metadata(b)?.len() == size && std::fs::read(a)? == std::fs::read(b)?)
}
