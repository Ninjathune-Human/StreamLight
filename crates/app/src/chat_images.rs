//! Images du tchat à l'antenne : emotes et badges téléchargés une fois, décodés, gardés en mémoire (cache borné).
//! Une image indisponible n'est jamais une erreur : le rendu écrit le nom de l'emote ou omet le badge.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use studio_chat_render::{decode_png, Image, ImageStore};
use studio_core::chat::{ChatMessage, Fragment};

/// Nombre d'images gardées au plus (emotes et badges ensemble).
pub const MAX_CACHED_IMAGES: usize = 256;
/// Taille maximale d'une image téléchargée : une emote ou un badge de Twitch pèse quelques dizaines de Ko.
const MAX_IMAGE_BYTES: usize = 512 * 1024;
/// Un échec n'est pas redemandé avant ce délai.
const RETRY_AFTER: Duration = Duration::from_secs(60);
/// Images demandées en même temps au plus pour un même rendu.
const MAX_PER_PREPARE: usize = 24;

#[async_trait]
pub trait ImageFetcher: Send + Sync {
    /// Octets de l'image, ou `None` (réponse en échec, trop lente ou trop grosse).
    async fn fetch(&self, url: &str) -> Option<Vec<u8>>;
}

/// Téléchargeur qui ne récupère rien (client HTTP indisponible) : le tchat s'affiche sans images.
pub struct NoFetcher;

#[async_trait]
impl ImageFetcher for NoFetcher {
    async fn fetch(&self, _url: &str) -> Option<Vec<u8>> {
        None
    }
}

/// Téléchargement HTTP avec délai maximal et taille bornée.
pub struct HttpFetcher {
    client: reqwest::Client,
}

impl HttpFetcher {
    pub fn new(timeout: Duration) -> Result<Self, String> {
        let client = reqwest::Client::builder().timeout(timeout).build().map_err(|e| e.to_string())?;
        Ok(Self { client })
    }
}

#[async_trait]
impl ImageFetcher for HttpFetcher {
    async fn fetch(&self, url: &str) -> Option<Vec<u8>> {
        let resp = self.client.get(url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        if resp.content_length().is_some_and(|n| n as usize > MAX_IMAGE_BYTES) {
            return None;
        }
        let bytes = resp.bytes().await.ok()?;
        (bytes.len() <= MAX_IMAGE_BYTES).then(|| bytes.to_vec())
    }
}

enum Entry {
    Ready(Arc<Image>),
    Failed(Instant),
}

#[derive(Default)]
struct Inner {
    entries: HashMap<String, Entry>,
    /// Du moins récemment utilisé au plus récemment utilisé.
    order: VecDeque<String>,
    badge_urls: HashMap<String, String>,
}

impl Inner {
    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_string());
    }

    fn put(&mut self, key: String, entry: Entry) {
        self.entries.insert(key.clone(), entry);
        self.touch(&key);
        while self.entries.len() > MAX_CACHED_IMAGES {
            match self.order.pop_front() {
                Some(old) => {
                    self.entries.remove(&old);
                }
                None => break,
            }
        }
    }
}

fn lock(m: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Cache des images du tchat. Clés : `e:<id>` pour une emote, `b:<set_id>/<id>` pour un badge.
pub struct ImageCache {
    fetcher: Arc<dyn ImageFetcher>,
    emote_url: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>,
    inner: Mutex<Inner>,
}

impl ImageCache {
    pub fn new(fetcher: Arc<dyn ImageFetcher>, emote_url: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>) -> Self {
        Self { fetcher, emote_url, inner: Mutex::new(Inner::default()) }
    }

    /// Cache de production : CDN statique de Twitch (`ImageCatalog::emote_url`).
    pub fn production() -> Result<Self, String> {
        let catalog = studio_twitch::ImageCatalog::default();
        Ok(Self::new(
            Arc::new(HttpFetcher::new(Duration::from_secs(5))?),
            Arc::new(move |id: &str| catalog.emote_url(id)),
        ))
    }

    /// Adresses des badges (clés `"<set_id>/<id>"`), issues du catalogue de Twitch.
    pub fn set_badge_urls(&self, urls: HashMap<String, String>) {
        lock(&self.inner).badge_urls = urls;
    }

    /// Nombre d'images (ou d'échecs récents) en mémoire.
    pub fn len(&self) -> usize {
        lock(&self.inner).entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Les images des messages donnés, téléchargées si besoin ; une image manquante est simplement absente.
    pub async fn prepare(&self, messages: &[ChatMessage]) -> ImageStore {
        let mut wanted: Vec<(String, String)> = Vec::new();
        {
            let inner = lock(&self.inner);
            let mut seen = std::collections::HashSet::new();
            for m in messages {
                for b in &m.badges {
                    let key = format!("b:{}/{}", b.set_id, b.id);
                    if !seen.insert(key.clone()) {
                        continue;
                    }
                    if let Some(url) = inner.badge_urls.get(&format!("{}/{}", b.set_id, b.id)).cloned() {
                        wanted.push((key, url));
                    }
                }
                for f in &m.fragments {
                    if let Fragment::Emote { id, .. } = f {
                        let key = format!("e:{id}");
                        if !seen.insert(key.clone()) {
                            continue;
                        }
                        if let Some(url) = (self.emote_url)(id) {
                            wanted.push((key, url));
                        }
                    }
                }
            }
            wanted.retain(|(key, _)| match inner.entries.get(key) {
                Some(Entry::Ready(_)) => false,
                Some(Entry::Failed(t)) => t.elapsed() >= RETRY_AFTER,
                None => true,
            });
        }
        wanted.truncate(MAX_PER_PREPARE);
        let fetches = wanted.into_iter().map(|(key, url)| {
            let fetcher = self.fetcher.clone();
            tokio::spawn(async move {
                let img = match fetcher.fetch(&url).await {
                    Some(bytes) => decode_png(&bytes).ok().map(Arc::new),
                    None => None,
                };
                (key, img)
            })
        });
        let handles: Vec<_> = fetches.collect();
        for h in handles {
            if let Ok((key, img)) = h.await {
                let entry = match img {
                    Some(i) => Entry::Ready(i),
                    None => Entry::Failed(Instant::now()),
                };
                lock(&self.inner).put(key, entry);
            }
        }
        // Assemblage, en marquant comme récemment utilisées les images servies.
        let mut store = ImageStore::new();
        let mut inner = lock(&self.inner);
        for m in messages {
            for b in &m.badges {
                let key = format!("b:{}/{}", b.set_id, b.id);
                if let Some(Entry::Ready(img)) = inner.entries.get(&key) {
                    store.insert_badge(&format!("{}/{}", b.set_id, b.id), img.clone());
                    inner.touch(&key);
                }
            }
            for f in &m.fragments {
                if let Fragment::Emote { id, .. } = f {
                    let key = format!("e:{id}");
                    if let Some(Entry::Ready(img)) = inner.entries.get(&key) {
                        store.insert_emote(id, img.clone());
                        inner.touch(&key);
                    }
                }
            }
        }
        store
    }
}
