//! Import de fonds : un pack de thème `.zip`, ou une vidéo ou une image libre qui devient un thème personnel.
//! Tout est écrit sous `themes\` (dossier de travail temporaire puis remplacement) ; aucun chemin n'est tiré du
//! contenu d'une archive : les noms de fichiers viennent du manifeste, contrôlés comme ceux de `load_theme`.

use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use studio_core::theme::{is_plain_file_name, is_valid_id, load_theme, Theme, IMAGE_EXTENSIONS, MAX_FILE_BYTES, MAX_PERSONAL_BYTES};

const MIB: u64 = 1024 * 1024;
/// Poids maximal de l'image servant d'affiche.
const MAX_POSTER_BYTES: u64 = 2 * MIB;
/// Taille maximale du manifeste d'un pack.
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const VIDEO_EXTENSIONS: [&str; 4] = ["mp4", "webm", "mov", "mkv"];

/// Bornes de poids, injectables pour les tests.
#[derive(Debug, Clone, Copy)]
pub struct ImportLimits {
    /// Chaque fichier d'un pack, contrôlé sur les octets réellement décompressés.
    pub pack_file_bytes: u64,
    /// Fichier libre importé comme thème personnel.
    pub personal_bytes: u64,
    /// Image servant d'affiche.
    pub poster_bytes: u64,
}

impl Default for ImportLimits {
    fn default() -> Self {
        Self { pack_file_bytes: MAX_FILE_BYTES, personal_bytes: MAX_PERSONAL_BYTES, poster_bytes: MAX_POSTER_BYTES }
    }
}

/// Échec d'import : une phrase en français, qui dit ce qui ne va pas et quoi faire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportError(pub String);

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ImportError {}

fn system(e: impl fmt::Display) -> ImportError {
    ImportError(format!("Import impossible : {e}"))
}

fn refused(why: impl fmt::Display) -> ImportError {
    ImportError(format!("Pack refusé : {why}"))
}

fn too_big(bytes: u64, max: u64) -> ImportError {
    let mo = |b: u64| (b + MIB / 2) / MIB;
    ImportError(format!("Fichier trop lourd ({} Mo). Le maximum est de {} Mo.", mo(bytes), mo(max)))
}

/// Dossier de travail : supprimé à la chute, sauf si l'import a réussi.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn import_background(path: &Path, themes_dir: &Path) -> Result<Theme, ImportError> {
    import_background_with(path, themes_dir, &ImportLimits::default())
}

pub fn import_background_with(path: &Path, themes_dir: &Path, limits: &ImportLimits) -> Result<Theme, ImportError> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let is_zip = ext == "zip";
    let is_video = VIDEO_EXTENSIONS.contains(&ext.as_str());
    let is_image = IMAGE_EXTENSIONS.contains(&ext.as_str());
    if !is_zip && !is_video && !is_image {
        return Err(ImportError("Ce type de fichier n'est pas pris en charge. Choisissez un pack .zip, une vidéo ou une image.".into()));
    }
    let meta = fs::metadata(path).map_err(system)?;
    if !meta.is_file() {
        return Err(system("ce n'est pas un fichier"));
    }
    if !is_zip && meta.len() > limits.personal_bytes {
        return Err(too_big(meta.len(), limits.personal_bytes));
    }
    fs::create_dir_all(themes_dir).map_err(system)?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let scratch = Scratch(themes_dir.join(format!(".import-{}-{nanos}", std::process::id())));
    fs::create_dir_all(&scratch.0).map_err(system)?;
    let (id, staged) = if is_zip { stage_pack(path, &scratch.0, limits)? } else { stage_free(path, &ext, is_image, &scratch.0, limits)? };
    let theme_dir = staged;
    load_theme(&theme_dir).map_err(|why| if is_zip { refused(why) } else { system(why) })?;
    install(&theme_dir, &themes_dir.join(&id), &scratch.0)?;
    load_theme(&themes_dir.join(&id)).map_err(system)
}

/// Remplace `target` par `staged` (un thème de même identifiant est mis à jour) ; en cas d'échec l'ancien reste.
fn install(staged: &Path, target: &Path, scratch: &Path) -> Result<(), ImportError> {
    let backup = scratch.join("ancien");
    let had_old = target.exists();
    if had_old {
        fs::rename(target, &backup).map_err(system)?;
    }
    if let Err(e) = fs::rename(staged, target) {
        if had_old {
            let _ = fs::rename(&backup, target);
        }
        return Err(system(e));
    }
    Ok(())
}

/// Identifiant d'un thème personnel : `perso-` puis le nom du fichier réduit en minuscules, chiffres et tirets.
fn personal_id(stem: &str) -> String {
    let mut slug = String::new();
    for c in stem.chars() {
        let c = match c {
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'à' | 'â' | 'ä' | 'À' | 'Â' | 'Ä' => 'a',
            'î' | 'ï' | 'Î' | 'Ï' => 'i',
            'ô' | 'ö' | 'Ô' | 'Ö' => 'o',
            'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            other => other.to_ascii_lowercase(),
        };
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let mut id = format!("perso-{}", if slug.is_empty() { "fond" } else { slug });
    id.truncate(64);
    id.trim_end_matches('-').to_string()
}

fn stage_free(path: &Path, ext: &str, is_image: bool, scratch: &Path, limits: &ImportLimits) -> Result<(String, PathBuf), ImportError> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let id = personal_id(&stem);
    let name: String = {
        let n = stem.trim();
        if n.is_empty() { "Fond".to_string() } else { n.chars().take(60).collect() }
    };
    let dir = scratch.join(&id);
    fs::create_dir_all(&dir).map_err(system)?;
    let file = format!("fond.{ext}");
    fs::copy(path, dir.join(&file)).map_err(system)?;
    let size = fs::metadata(dir.join(&file)).map_err(system)?.len();
    // Affiche : l'image elle-même, si elle tient dans la borne et que l'interface sait l'afficher (png, jpeg).
    let poster = (is_image && matches!(ext, "png" | "jpg" | "jpeg") && size <= limits.poster_bytes).then(|| file.clone());
    let clip = |p: &Option<String>| match p {
        Some(p) => serde_json::json!({ "video": file, "poster": p }),
        None => serde_json::json!({ "video": file }),
    };
    let manifest = serde_json::json!({
        "schema": 1,
        "id": id,
        "name": { "fr": name },
        "personal": true,
        "scenes": { "starting": clip(&poster), "pause": clip(&poster), "ending": clip(&poster) },
    });
    fs::write(dir.join("theme.json"), serde_json::to_vec_pretty(&manifest).map_err(system)?).map_err(system)?;
    Ok((id, dir))
}

fn stage_pack(path: &Path, scratch: &Path, limits: &ImportLimits) -> Result<(String, PathBuf), ImportError> {
    let file = fs::File::open(path).map_err(system)?;
    let mut zip = zip::ZipArchive::new(file).map_err(system)?;
    let names: Vec<String> = zip.file_names().filter_map(Result::ok).map(|n| n.into_owned()).collect();
    // `theme.json` à la racine, ou dans un unique dossier de premier niveau.
    let prefix = if names.iter().any(|n| n == "theme.json") {
        String::new()
    } else {
        let inside: Vec<&String> = names.iter().filter(|n| n.ends_with("/theme.json") && n.matches('/').count() == 1).collect();
        match inside.as_slice() {
            [one] => one.trim_end_matches("theme.json").to_string(),
            _ => return Err(ImportError("Ce .zip n'est pas un pack de thème : theme.json est absent.".into())),
        }
    };
    let manifest_bytes = read_entry(&mut zip, &format!("{prefix}theme.json"), MAX_MANIFEST_BYTES).map_err(|e| match e {
        EntryError::TooBig => refused("theme.json trop gros"),
        EntryError::Missing => ImportError("Ce .zip n'est pas un pack de thème : theme.json est absent.".into()),
        EntryError::Other(e) => system(e),
    })?;
    let value: serde_json::Value = serde_json::from_slice(&manifest_bytes).map_err(|e| refused(format!("theme.json mal formé : {e}")))?;
    let id = value.get("id").and_then(|v| v.as_str()).filter(|i| is_valid_id(i)).ok_or_else(|| refused("identifiant absent ou invalide"))?.to_string();
    // Fichiers cités, dans l'ordre du manifeste, sans doublon.
    let mut cited: Vec<String> = Vec::new();
    if let Some(scenes) = value.get("scenes").and_then(|s| s.as_object()) {
        for clip in scenes.values() {
            for key in ["video", "poster"] {
                if let Some(n) = clip.get(key).and_then(|v| v.as_str()) {
                    if !is_plain_file_name(n) {
                        return Err(refused(format!("nom de fichier « {n} » refusé")));
                    }
                    if !cited.iter().any(|c| c == n) {
                        cited.push(n.to_string());
                    }
                }
            }
        }
    }
    let dir = scratch.join(&id);
    fs::create_dir_all(&dir).map_err(system)?;
    fs::write(dir.join("theme.json"), &manifest_bytes).map_err(system)?;
    for name in &cited {
        let mut entry = match zip.by_name(&format!("{prefix}{name}")) {
            Ok(e) => e,
            Err(zip::result::ZipError::FileNotFound) => return Err(refused(format!("fichier « {name} » manquant"))),
            Err(e) => return Err(system(e)),
        };
        if !entry.is_file() {
            return Err(refused(format!("« {name} » n'est pas un fichier")));
        }
        let declared = entry.size();
        let mut out = fs::File::create(dir.join(name)).map_err(system)?;
        // Le poids compte les octets réellement décompressés, pas la taille annoncée par l'archive.
        let mut written: u64 = 0;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = entry.read(&mut buf).map_err(system)?;
            if n == 0 {
                break;
            }
            written += n as u64;
            if written > limits.pack_file_bytes {
                return Err(too_big(declared.max(written), limits.pack_file_bytes));
            }
            out.write_all(&buf[..n]).map_err(system)?;
        }
    }
    Ok((id, dir))
}

enum EntryError {
    Missing,
    TooBig,
    Other(String),
}

fn read_entry(zip: &mut zip::ZipArchive<fs::File>, name: &str, max: u64) -> Result<Vec<u8>, EntryError> {
    let entry = match zip.by_name(name) {
        Ok(e) => e,
        Err(zip::result::ZipError::FileNotFound) => return Err(EntryError::Missing),
        Err(e) => return Err(EntryError::Other(e.to_string())),
    };
    let mut bytes = Vec::new();
    entry.take(max + 1).read_to_end(&mut bytes).map_err(|e| EntryError::Other(e.to_string()))?;
    if bytes.len() as u64 > max {
        return Err(EntryError::TooBig);
    }
    Ok(bytes)
}
