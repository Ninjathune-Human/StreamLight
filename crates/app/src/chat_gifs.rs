//! Emotes animées du tchat : les GIF sont téléchargés une seule fois dans le dossier de cache de l'application
//! (`cache\tchat\gif`) et le moteur de diffusion les lit depuis le disque. Dossier borné, échecs retenus.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::chat_images::ImageFetcher;

/// Fichiers GIF gardés au plus sur le disque (les plus anciens sont supprimés).
pub const MAX_GIF_FILES: usize = 64;
/// Téléchargements lancés au plus à chaque demande.
const MAX_PER_PREPARE: usize = 8;
/// Délai avant de redemander un GIF en échec.
const RETRY_AFTER: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Inner {
    ready: HashSet<String>,
    failed: HashMap<String, Instant>,
}

fn lock(m: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct GifCache {
    fetcher: Arc<dyn ImageFetcher>,
    url: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>,
    dir: PathBuf,
    inner: Mutex<Inner>,
}

fn is_gif(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

/// Identifiant sûr pour un nom de fichier : lettres, chiffres et tiret bas seulement.
fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl GifCache {
    pub fn new(fetcher: Arc<dyn ImageFetcher>, url: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>, dir: PathBuf) -> Self {
        Self { fetcher, url, dir, inner: Mutex::new(Inner::default()) }
    }

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.gif"))
    }

    /// Chemin du GIF de chaque identifiant demandé, téléchargé au besoin ; un identifiant sans GIF (échec,
    /// contenu qui n'est pas un GIF, identifiant refusé) est absent du résultat.
    pub async fn prepare(&self, ids: &[String]) -> HashMap<String, PathBuf> {
        let mut out = HashMap::new();
        let mut to_fetch: Vec<(String, String)> = Vec::new();
        {
            let mut inner = lock(&self.inner);
            for id in ids {
                if !safe_id(id) || out.contains_key(id) || to_fetch.iter().any(|(i, _)| i == id) {
                    continue;
                }
                if inner.ready.contains(id) && self.file(id).exists() {
                    out.insert(id.clone(), self.file(id));
                } else if self.file(id).exists() {
                    // Fichier d'un lancement précédent.
                    inner.ready.insert(id.clone());
                    out.insert(id.clone(), self.file(id));
                } else if inner.failed.get(id).is_some_and(|t| t.elapsed() < RETRY_AFTER) {
                    continue;
                } else if let Some(url) = (self.url)(id) {
                    to_fetch.push((id.clone(), url));
                }
            }
        }
        to_fetch.truncate(MAX_PER_PREPARE);
        if !to_fetch.is_empty() {
            let _ = std::fs::create_dir_all(&self.dir);
        }
        let handles: Vec<_> = to_fetch
            .into_iter()
            .map(|(id, url)| {
                let fetcher = self.fetcher.clone();
                tokio::spawn(async move { (id, fetcher.fetch(&url).await) })
            })
            .collect();
        for h in handles {
            let Ok((id, bytes)) = h.await else { continue };
            let stored = bytes.filter(|b| is_gif(b)).and_then(|b| {
                // Écriture dans un fichier temporaire puis renommage : jamais de GIF à moitié écrit.
                let tmp = self.dir.join(format!("{id}.tmp"));
                std::fs::write(&tmp, b).ok()?;
                std::fs::rename(&tmp, self.file(&id)).ok()
            });
            let mut inner = lock(&self.inner);
            if stored.is_some() {
                inner.ready.insert(id.clone());
                out.insert(id.clone(), self.file(&id));
            } else {
                inner.failed.insert(id, Instant::now());
            }
        }
        self.trim(&out);
        out
    }

    /// Supprime les GIF les plus anciens au-delà de `MAX_GIF_FILES`, sauf ceux qui viennent d'être servis.
    fn trim(&self, keep: &HashMap<String, PathBuf>) {
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return };
        let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|x| x == "gif"))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        if files.len() <= MAX_GIF_FILES {
            return;
        }
        files.sort();
        let excess = files.len() - MAX_GIF_FILES;
        let kept: HashSet<&PathBuf> = keep.values().collect();
        let mut removed = Vec::new();
        for (_, p) in files.iter().filter(|(_, p)| !kept.contains(p)).take(excess) {
            if std::fs::remove_file(p).is_ok() {
                removed.push(p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
            }
        }
        let mut inner = lock(&self.inner);
        for id in removed {
            inner.ready.remove(&id);
        }
    }
}
