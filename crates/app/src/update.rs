//! Mise à jour de l'application : lecture de la dernière version publiée sur GitHub, téléchargement de l'installateur,
//! contrôle de sa taille et de son empreinte SHA-256, lancement silencieux. Règles reprises de DriverSD-Neo-Custom :
//! adresse de téléchargement imposée, refus (et suppression) si la taille ou l'empreinte diffère, silence sans réseau.
//! Rien n'est écrit en dehors du dossier de mise à jour.

use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use async_trait::async_trait;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::CommandError;

/// Les seules adresses de téléchargement acceptées.
pub const REPO_PREFIX: &str = "https://github.com/Ninjathune-Human/StreamLight/releases/download/";
/// Dernière version publiée (API GitHub, sans compte).
pub const LATEST_URL: &str = "https://api.github.com/repos/Ninjathune-Human/StreamLight/releases/latest";
/// Nom stable de l'installateur dans chaque version (le workflow le fixe).
pub const INSTALLER_NAME: &str = "StreamLight-Setup.exe";
/// Arguments de l'installateur NSIS de Tauri : `/S` silencieux, `/UPDATE` mode mise à jour, `/R` relance l'application installée.
pub const INSTALLER_ARGS: [&str; 3] = ["/S", "/UPDATE", "/R"];
/// Version de cette construction : inscrite par le workflow (`STREAMLIGHT_VERSION`), `0.0.0` sinon.
pub const CURRENT_VERSION: &str = match option_env!("STREAMLIGHT_VERSION") {
    Some(v) => v,
    None => "0.0.0",
};
/// Taille maximale acceptée pour l'installateur.
const MAX_INSTALLER_BYTES: u64 = 400 * 1024 * 1024;
/// Réponse de l'API : quelques ko ; au-delà on refuse.
const MAX_LATEST_BYTES: u64 = 1024 * 1024;
const PENDING_FILE: &str = "update-pending";

/// Numéro de version `majeur.mineur.correctif`, comparé numériquement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Forme de l'étiquette GitHub : `v0.1.22`.
    pub fn tag(&self) -> String {
        format!("v{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Lit `v0.1.22` ou `0.1.22` ; tout le reste (suffixe, parties en trop ou en moins, nombre énorme) est refusé.
pub fn parse_version(text: &str) -> Option<Version> {
    let t = text.strip_prefix('v').unwrap_or(text);
    let mut parts = t.split('.');
    let mut next = || {
        let p = parts.next()?;
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        p.parse::<u32>().ok()
    };
    let v = Version(next()?, next()?, next()?);
    parts.next().is_none().then_some(v)
}

/// Une version publiée dont l'installateur est complet et sur ce dépôt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub tag: String,
    pub url: String,
    pub size: u64,
    /// SHA-256 en hexadécimal minuscule (64 caractères).
    pub sha256: String,
}

/// Lit la réponse de `releases/latest`. Refuse tout ce qui n'est pas exactement l'attendu.
pub fn parse_latest(body: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| "réponse illisible".to_string())?;
    if v.get("draft").and_then(|d| d.as_bool()).unwrap_or(false) || v.get("prerelease").and_then(|d| d.as_bool()).unwrap_or(false) {
        return Err("version non publiée".into());
    }
    let tag = v.get("tag_name").and_then(|t| t.as_str()).ok_or("étiquette absente")?;
    let version = parse_version(tag).ok_or("numéro de version illisible")?;
    let asset = v
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|a| a.iter().find(|x| x.get("name").and_then(|n| n.as_str()) == Some(INSTALLER_NAME)))
        .ok_or("installateur absent")?;
    if asset.get("state").and_then(|s| s.as_str()) != Some("uploaded") {
        return Err("installateur pas encore envoyé".into());
    }
    let url = asset.get("browser_download_url").and_then(|u| u.as_str()).ok_or("adresse absente")?;
    // Adresse exacte : ce dépôt, https, étiquette de cette version, nom stable.
    if url != format!("{REPO_PREFIX}{tag}/{INSTALLER_NAME}") {
        return Err("adresse de téléchargement refusée".into());
    }
    let size = asset.get("size").and_then(|s| s.as_u64()).filter(|s| (1..=MAX_INSTALLER_BYTES).contains(s)).ok_or("taille invalide")?;
    let digest = asset.get("digest").and_then(|d| d.as_str()).ok_or("empreinte absente")?;
    let hex = digest.strip_prefix("sha256:").ok_or("empreinte d'un autre type")?;
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("empreinte mal formée".into());
    }
    Ok(Release { version, tag: tag.to_string(), url: url.to_string(), size, sha256: hex.to_ascii_lowercase() })
}

/// Fichier téléchargé refusé : sa taille ou son empreinte diffère de celles publiées par GitHub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyError(pub String);

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Contrôle la taille puis l'empreinte du fichier (lu par morceaux).
pub fn verify_file(path: &Path, release: &Release) -> Result<(), VerifyError> {
    let unreadable = |e: std::io::Error| VerifyError(format!("le fichier téléchargé est illisible ({e})"));
    let mut file = std::fs::File::open(path).map_err(unreadable)?;
    if file.metadata().map_err(unreadable)?.len() != release.size {
        return Err(VerifyError("la taille du fichier téléchargé ne correspond pas à celle publiée".into()));
    }
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(unreadable)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let got: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != release.sha256 {
        return Err(VerifyError("l'empreinte du fichier téléchargé ne correspond pas à celle publiée".into()));
    }
    Ok(())
}

/// État de la mise à jour pour l'interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDto {
    /// Version de cette construction (`0.1.21`).
    pub current: String,
    /// Étiquette de la version proposée (`v0.1.22`), absente si l'application est à jour.
    pub available: Option<String>,
    /// `idle`, `downloading`, `installing` ou `failed`.
    pub phase: String,
    /// Avancement du téléchargement, en pour cent.
    pub percent: Option<u8>,
    /// Vrai pendant un direct : rien ne se télécharge ni ne s'installe.
    pub blocked: bool,
    /// Raison du dernier échec (phase `failed`).
    pub error: Option<String>,
    /// « Mise à jour vers v0.1.N installée. », donné une seule fois, au premier démarrage de la nouvelle version.
    pub installed: Option<String>,
    /// Résultat d'une recherche à la main : `available`, `current` ou `failed`.
    pub check: Option<String>,
}

/// Résultat d'une recherche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckOutcome {
    Available,
    Current,
    Failed,
}

impl CheckOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Current => "current",
            Self::Failed => "failed",
        }
    }
}

/// Origine des versions et des fichiers (GitHub en production, factice dans les tests).
#[async_trait]
pub trait UpdateSource: Send + Sync {
    /// Corps de la réponse `releases/latest`.
    async fn latest(&self) -> Result<String, String>;
    /// Télécharge `url` dans `dest`, en signalant `(octets reçus, octets attendus ou 0)`.
    async fn download(&self, url: &str, dest: &Path, progress: &(dyn Fn(u64, u64) + Send + Sync)) -> Result<(), String>;
}

/// Lanceur de l'installateur.
pub trait Launcher: Send + Sync {
    fn launch(&self, installer: &Path) -> Result<(), String>;
}

/// Lance l'installateur NSIS en silencieux, détaché de l'application (qui quitte ensuite).
pub struct InstallerLauncher;

impl Launcher for InstallerLauncher {
    fn launch(&self, installer: &Path) -> Result<(), String> {
        std::process::Command::new(installer).args(INSTALLER_ARGS).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

/// GitHub : API des versions et téléchargement des fichiers.
pub struct HttpSource {
    client: reqwest::Client,
}

impl HttpSource {
    pub fn new() -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder().user_agent(concat!("StreamLight-updater/", env!("CARGO_PKG_VERSION"))).connect_timeout(Duration::from_secs(10)).build()?;
        Ok(Self { client })
    }
}

#[async_trait]
impl UpdateSource for HttpSource {
    async fn latest(&self) -> Result<String, String> {
        let resp = self
            .client
            .get(LATEST_URL)
            .header("Accept", "application/vnd.github+json")
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("réponse {}", resp.status()));
        }
        if resp.content_length().is_some_and(|n| n > MAX_LATEST_BYTES) {
            return Err("réponse trop grosse".into());
        }
        let body = resp.text().await.map_err(|e| e.to_string())?;
        if body.len() as u64 > MAX_LATEST_BYTES {
            return Err("réponse trop grosse".into());
        }
        Ok(body)
    }

    async fn download(&self, url: &str, dest: &Path, progress: &(dyn Fn(u64, u64) + Send + Sync)) -> Result<(), String> {
        let mut resp = self.client.get(url).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("réponse {}", resp.status()));
        }
        let total = resp.content_length().unwrap_or(0);
        let mut out = std::fs::File::create(dest).map_err(|e| e.to_string())?;
        let mut done: u64 = 0;
        loop {
            let chunk = tokio::time::timeout(Duration::from_secs(30), resp.chunk()).await.map_err(|_| "délai dépassé".to_string())?.map_err(|e| e.to_string())?;
            let Some(chunk) = chunk else { break };
            done += chunk.len() as u64;
            if done > MAX_INSTALLER_BYTES {
                return Err("fichier trop gros".into());
            }
            out.write_all(&chunk).map_err(|e| e.to_string())?;
            progress(done, total);
        }
        out.flush().map_err(|e| e.to_string())
    }
}

/// Origine de repli quand le client HTTP n'a pas pu être construit : aucune recherche n'aboutit.
pub struct NoSource;

#[async_trait]
impl UpdateSource for NoSource {
    async fn latest(&self) -> Result<String, String> {
        Err("réseau indisponible".into())
    }
    async fn download(&self, _url: &str, _dest: &Path, _progress: &(dyn Fn(u64, u64) + Send + Sync)) -> Result<(), String> {
        Err("réseau indisponible".into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    Idle,
    Downloading(u8),
    Installing,
    Failed(String),
}

struct Inner {
    available: Option<Release>,
    phase: Phase,
    installed: Option<String>,
}

/// Machine d'états de la mise à jour.
pub struct Updater {
    current: Version,
    current_text: String,
    dir: PathBuf,
    source: Arc<dyn UpdateSource>,
    launcher: Arc<dyn Launcher>,
    inner: Mutex<Inner>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Updater {
    /// `dir` : dossier réservé aux fichiers de mise à jour (vidé de ses fichiers au démarrage). Si un repère laissé par
    /// l'installation précédente porte le numéro de cette version, « installée » sera annoncé une fois.
    pub fn new(current: &str, dir: PathBuf, source: Arc<dyn UpdateSource>, launcher: Arc<dyn Launcher>) -> Self {
        let version = parse_version(current).unwrap_or(Version(0, 0, 0));
        let mut installed = None;
        if let Ok(pending) = std::fs::read_to_string(dir.join(PENDING_FILE)) {
            if pending.trim() == version.tag() {
                installed = Some(format!("Mise à jour vers {} installée.", version.tag()));
            }
        }
        // Anciens installateurs, téléchargements interrompus et repère : un installateur encore en cours d'exécution
        // reste verrouillé par Windows, il sera retiré au démarrage suivant.
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten() {
                if e.file_type().is_ok_and(|t| t.is_file()) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        Self {
            current: version,
            current_text: format!("{}.{}.{}", version.0, version.1, version.2),
            dir,
            source,
            launcher,
            inner: Mutex::new(Inner { available: None, phase: Phase::Idle, installed }),
        }
    }

    /// Instantané pour l'interface. `live` : un direct est en cours.
    pub fn state(&self, live: bool) -> UpdateDto {
        let mut inner = lock(&self.inner);
        let (phase, percent, error) = match &inner.phase {
            Phase::Idle => ("idle", None, None),
            Phase::Downloading(p) => ("downloading", Some(*p), None),
            Phase::Installing => ("installing", None, None),
            Phase::Failed(e) => ("failed", None, Some(e.clone())),
        };
        UpdateDto {
            current: self.current_text.clone(),
            available: inner.available.as_ref().map(|r| r.tag.clone()),
            phase: phase.to_string(),
            percent,
            blocked: live,
            error,
            installed: inner.installed.take(),
            check: None,
        }
    }

    /// Interroge GitHub. L'état connu n'est modifié que par une réponse valide.
    pub async fn check(&self) -> CheckOutcome {
        let release = match self.source.latest().await {
            Ok(body) => match parse_latest(&body) {
                Ok(r) => r,
                Err(_) => return CheckOutcome::Failed,
            },
            Err(_) => return CheckOutcome::Failed,
        };
        let newer = release.version > self.current;
        lock(&self.inner).available = newer.then_some(release);
        if newer {
            CheckOutcome::Available
        } else {
            CheckOutcome::Current
        }
    }

    /// Une minute après le démarrage, puis toutes les 24 h. Silence sans réseau : le résultat est ignoré.
    pub async fn run_schedule(self: Arc<Self>, first: Duration, every: Duration) {
        tokio::time::sleep(first).await;
        loop {
            let _ = self.check().await;
            tokio::time::sleep(every).await;
        }
    }

    fn fail(&self, message: String) {
        lock(&self.inner).phase = Phase::Failed(message);
    }

    /// Télécharge, contrôle puis lance l'installateur ; `on_exit` quitte l'application une fois l'installateur lancé.
    /// Rien ne démarre pendant un direct (`live`), ni si un téléchargement est déjà en cours.
    pub fn install(self: &Arc<Self>, live: Arc<dyn Fn() -> bool + Send + Sync>, on_exit: Arc<dyn Fn() + Send + Sync>) -> Result<(), CommandError> {
        let release = {
            let mut inner = lock(&self.inner);
            if matches!(inner.phase, Phase::Downloading(_) | Phase::Installing) {
                return Err(CommandError::new("mise_a_jour", "Une mise à jour est déjà en cours."));
            }
            if live() {
                return Err(CommandError::new("en_direct", "Mise à jour impossible pendant un direct : elle sera proposée après."));
            }
            let Some(release) = inner.available.clone() else {
                return Err(CommandError::new("mise_a_jour", "Aucune mise à jour à installer."));
            };
            inner.phase = Phase::Downloading(0);
            release
        };
        let me = self.clone();
        tokio::spawn(async move { me.run_install(release, live, on_exit).await });
        Ok(())
    }

    async fn run_install(self: Arc<Self>, release: Release, live: Arc<dyn Fn() -> bool + Send + Sync>, on_exit: Arc<dyn Fn() + Send + Sync>) {
        let dest = self.dir.join(format!("StreamLight-Setup-{}.exe", release.tag));
        let part = self.dir.join(format!("StreamLight-Setup-{}.exe.part", release.tag));
        let cleanup = |paths: &[&Path]| {
            for p in paths {
                let _ = std::fs::remove_file(p);
            }
        };
        if let Err(e) = std::fs::create_dir_all(&self.dir) {
            self.fail(format!("Mise à jour impossible : {e}."));
            return;
        }
        cleanup(&[&part, &dest]);
        let me = self.clone();
        let size = release.size.max(1);
        let progress = move |done: u64, _total: u64| {
            let pct = (done.saturating_mul(100) / size).min(100) as u8;
            lock(&me.inner).phase = Phase::Downloading(pct);
        };
        if self.source.download(&release.url, &part, &progress).await.is_err() {
            cleanup(&[&part]);
            self.fail("Téléchargement impossible : vérifiez la connexion à Internet.".into());
            return;
        }
        let checked = {
            let (p, r) = (part.clone(), release.clone());
            tokio::task::spawn_blocking(move || verify_file(&p, &r)).await
        };
        match checked {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                cleanup(&[&part]);
                self.fail(format!("Mise à jour refusée : {e}. Rien n'a été installé."));
                return;
            }
            Err(_) => {
                cleanup(&[&part]);
                self.fail("Mise à jour interrompue.".into());
                return;
            }
        }
        if let Err(e) = std::fs::rename(&part, &dest) {
            cleanup(&[&part]);
            self.fail(format!("Mise à jour impossible : {e}."));
            return;
        }
        // Un direct a pu commencer pendant le téléchargement : rien ne s'installe, la ligne reviendra après.
        if live() {
            cleanup(&[&dest]);
            lock(&self.inner).phase = Phase::Idle;
            return;
        }
        let marker = self.dir.join(PENDING_FILE);
        let _ = std::fs::write(&marker, release.tag.as_bytes());
        match self.launcher.launch(&dest) {
            Ok(()) => {
                lock(&self.inner).phase = Phase::Installing;
                on_exit();
            }
            Err(e) => {
                cleanup(&[&dest, &marker]);
                self.fail(format!("L'installateur n'a pas pu démarrer : {e}."));
            }
        }
    }
}
