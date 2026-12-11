//! Jaquettes des catégories Twitch : téléchargées à l'exécution (jamais dans le dépôt ni dans l'installateur),
//! gardées en mémoire (cache borné) et remises à l'interface sous forme d'adresse `data:`, ce qui évite
//! d'élargir la politique de sécurité du contenu (`img-src 'self' data:`).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;

use crate::chat_images::ImageFetcher;

/// Seules les jaquettes du CDN de Twitch sont téléchargées : l'adresse vient d'un fichier modifiable.
const ALLOWED_PREFIX: &str = "https://static-cdn.jtvnw.net/ttv-boxart/";
const MAX_URL_LEN: usize = 300;
const MAX_ENTRIES: usize = 128;
const RETRY_AFTER: Duration = Duration::from_secs(60);

/// Vrai pour une adresse de jaquette du CDN de Twitch, sans espace ni caractère de contrôle.
pub fn allowed_url(url: &str) -> bool {
    url.len() <= MAX_URL_LEN
        && url.starts_with(ALLOWED_PREFIX)
        && url.len() > ALLOWED_PREFIX.len()
        && !url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"' || c == '\'' || c == '<' || c == '>')
}

fn mime_of(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else {
        None
    }
}

enum Entry {
    Ready(String),
    Failed(Instant),
}

#[derive(Default)]
struct Inner {
    entries: HashMap<String, Entry>,
    order: VecDeque<String>,
}

pub struct BoxArtCache {
    fetcher: Arc<dyn ImageFetcher>,
    inner: Mutex<Inner>,
}

impl BoxArtCache {
    pub fn new(fetcher: Arc<dyn ImageFetcher>) -> Self {
        Self { fetcher, inner: Mutex::new(Inner::default()) }
    }

    /// `data:image/...;base64,...` de la jaquette, ou `None` (adresse refusée, réseau, image inconnue).
    pub async fn get(&self, url: &str) -> Option<String> {
        if !allowed_url(url) {
            return None;
        }
        {
            let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            match inner.entries.get(url) {
                Some(Entry::Ready(d)) => return Some(d.clone()),
                Some(Entry::Failed(t)) if t.elapsed() < RETRY_AFTER => return None,
                _ => {}
            }
        }
        let entry = match self.fetcher.fetch(url).await {
            Some(bytes) => match mime_of(&bytes) {
                Some(mime) => Entry::Ready(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes))),
                None => Entry::Failed(Instant::now()),
            },
            None => Entry::Failed(Instant::now()),
        };
        let out = match &entry {
            Entry::Ready(d) => Some(d.clone()),
            Entry::Failed(_) => None,
        };
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.entries.insert(url.to_string(), entry).is_none() {
            inner.order.push_back(url.to_string());
        }
        while inner.entries.len() > MAX_ENTRIES {
            match inner.order.pop_front() {
                Some(old) => {
                    inner.entries.remove(&old);
                }
                None => break,
            }
        }
        out
    }
}
