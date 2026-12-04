//! Configuration de l'application, stockée en fichier JSON.
//!
//! Le fichier ne contient jamais de jeton : la structure `Config` n'a aucun champ prévu pour cela,
//! les jetons vivent uniquement dans le coffre du système (voir `studio-twitch`, module `auth`).

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static TMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

use serde::{Deserialize, Serialize};

/// Réglages persistants. `client_id` est l'identifiant public de l'application Twitch (type Public,
/// sans secret) ; `channel_login` est le nom de la chaîne, en minuscules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub client_id: String,
    pub channel_login: String,
}

/// Erreur de lecture ou d'écriture de la configuration. Les messages citent le chemin du fichier
/// mais jamais son contenu.
#[derive(Debug)]
pub enum ConfigError {
    Io { path: PathBuf, message: String },
    Corrupt { path: PathBuf, message: String },
    EmptyClientId,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io { path, message } => {
                write!(f, "Impossible d'accéder à la configuration {} : {message}", path.display())
            }
            ConfigError::Corrupt { path, message } => {
                write!(f, "Fichier de configuration illisible {} : {message}", path.display())
            }
            ConfigError::EmptyClientId => {
                write!(f, "L'identifiant client Twitch ne peut pas être vide")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Chemin par défaut : `<dossier de configuration>/obs-leger/config.json`
    /// (`%APPDATA%` sous Windows). `None` si le système n'indique aucun dossier.
    pub fn default_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("obs-leger").join("config.json"))
    }

    /// Lit la configuration. Un fichier absent donne `Ok(None)` (premier lancement) ;
    /// un fichier illisible donne `ConfigError::Corrupt` avec son chemin. Le nom de la chaîne est
    /// nettoyé (espaces retirés, minuscules).
    pub fn load_from(path: &Path) -> Result<Option<Config>, ConfigError> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                return Err(ConfigError::Io { path: path.to_path_buf(), message: e.to_string() })
            }
        };
        let mut c: Config = serde_json::from_str(&text).map_err(|e| ConfigError::Corrupt {
            path: path.to_path_buf(),
            // Ni `e` ni le texte ne sont recopiés : seul l'emplacement de l'erreur est cité.
            message: format!("JSON invalide (ligne {}, colonne {})", e.line(), e.column()),
        })?;
        c.channel_login = c.channel_login.trim().to_lowercase();
        Ok(Some(c))
    }

    /// Écrit la configuration de façon atomique (fichier temporaire voisin puis renommage) et crée
    /// les dossiers parents. Refuse un `client_id` vide.
    pub fn save_to(&self, path: &Path) -> Result<(), ConfigError> {
        if self.client_id.trim().is_empty() {
            return Err(ConfigError::EmptyClientId);
        }
        let io = |e: std::io::Error| ConfigError::Io { path: path.to_path_buf(), message: e.to_string() };
        let normalised = Config {
            client_id: self.client_id.trim().to_string(),
            channel_login: self.channel_login.trim().to_lowercase(),
        };
        let json = serde_json::to_string_pretty(&normalised).map_err(|e| ConfigError::Io {
            path: path.to_path_buf(),
            message: e.to_string(),
        })?;
        let dir = match path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        };
        fs::create_dir_all(&dir).map_err(io)?;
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
        if let Err(e) = written {
            let _ = fs::remove_file(&tmp);
            return Err(io(e));
        }
        Ok(())
    }
}
