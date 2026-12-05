//! Journal du moteur : un seul fichier tournant (`obs-leger.log`, sauvegarde `obs-leger.log.1`)
//! dans `%APPDATA%\obs-leger\logs`, qui reçoit à la fois la sortie de libobs et les messages du
//! moteur. Aucun secret n'y entre : les valeurs enregistrées par `register_secret` (clé de
//! diffusion) et tout jeton de la forme `live_...` sont masqués avant l'écriture.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

/// Taille à partir de laquelle le journal passe en sauvegarde.
pub const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
const LOG_NAME: &str = "obs-leger.log";

static SECRETS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static LOG: Mutex<Option<LogFile>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Fichier de journal à rotation simple : au-delà de `max_bytes`, il devient `<nom>.1` (l'ancienne
/// sauvegarde est remplacée) et un fichier neuf commence.
#[derive(Debug)]
pub struct LogFile {
    path: PathBuf,
    max_bytes: u64,
    file: File,
    size: u64,
}

impl LogFile {
    pub fn open(path: &Path, max_bytes: u64) -> std::io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        Ok(Self { path: path.to_path_buf(), max_bytes, file, size })
    }

    pub fn write_line(&mut self, line: &str) -> std::io::Result<()> {
        let needed = line.len() as u64 + 1;
        if self.size > 0 && self.size + needed > self.max_bytes {
            self.rotate()?;
        }
        self.file.write_all(line.as_bytes())?;
        self.file.write_all(b"\n")?;
        self.size += needed;
        Ok(())
    }

    fn rotate(&mut self) -> std::io::Result<()> {
        let mut backup = self.path.clone().into_os_string();
        backup.push(".1");
        let backup = PathBuf::from(backup);
        let _ = fs::remove_file(&backup);
        fs::rename(&self.path, &backup)?;
        self.file = OpenOptions::new().create(true).append(true).open(&self.path)?;
        self.size = 0;
        Ok(())
    }
}

/// Enregistre une valeur à ne jamais écrire dans le journal (clé de diffusion). Les valeurs de
/// moins de quatre caractères sont ignorées : elles masqueraient du texte ordinaire.
pub fn register_secret(secret: &str) {
    let secret = secret.trim();
    if secret.chars().count() >= 4 {
        let mut s = lock(&SECRETS);
        if !s.iter().any(|x| x == secret) {
            s.push(secret.to_string());
        }
    }
}

/// Masque les secrets enregistrés et tout mot commençant par `live_` (forme des clés Twitch).
pub fn redact(text: &str) -> String {
    let mut out = text.to_string();
    for secret in lock(&SECRETS).iter() {
        out = out.replace(secret.as_str(), "***");
    }
    let mut result = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(i) = rest.find("live_") {
        result.push_str(&rest[..i]);
        result.push_str("live_***");
        let after = &rest[i + 5..];
        let end = after
            .char_indices()
            .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '_'))
            .map(|(k, _)| k)
            .unwrap_or(after.len());
        rest = &after[end..];
    }
    result.push_str(rest);
    result
}

/// Dossier du journal : `%APPDATA%\obs-leger\logs`.
pub fn default_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("obs-leger").join("logs"))
}

/// Ouvre le journal global dans `dir` (créé au besoin) et renvoie son chemin.
pub fn init(dir: &Path) -> std::io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(LOG_NAME);
    *lock(&LOG) = Some(LogFile::open(&path, MAX_LOG_BYTES)?);
    Ok(path)
}

/// Date et heure UTC lisibles, sans dépendance (algorithme des jours civils de H. Hinnant).
pub fn utc_stamp(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", rem / 3600, (rem % 3600) / 60, rem % 60)
}

/// Écrit une ligne `heure [niveau] message` (secrets masqués). Sans journal ouvert, ne fait rien ;
/// une erreur d'écriture est ignorée (le journal ne doit jamais arrêter la diffusion).
pub fn log(level: &str, message: &str) {
    let line = format!("{} [{level}] {}", utc_stamp(SystemTime::now()), redact(message));
    if let Some(file) = lock(&LOG).as_mut() {
        let _ = file.write_line(&line);
    }
}

pub fn info(message: &str) {
    log("moteur", message);
}

pub fn warn(message: &str) {
    log("moteur ATTENTION", message);
}

pub fn error(message: &str) {
    log("moteur ERREUR", message);
}
