//! Tchat de l'iPad : ce que le coeur demande à Twitch pour le servir (catalogue de badges et flux
//! des messages), derrière un trait pour que les tests n'aient besoin d'aucun réseau.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use studio_twitch::{
    ChatStream, ChatSubscriber, HttpTwitch, TwitchError, EVENTSUB_WS_URL,
};
use tokio::task::JoinHandle;

#[async_trait]
pub trait ChatBackend: Send + Sync {
    /// Catalogue des badges, clés `"<set_id>/<id>"` (voir `ImageCatalog::badge_map`).
    async fn badge_catalog(&self) -> Result<HashMap<String, String>, TwitchError>;
    /// Ouvre le flux des messages. À appeler depuis un runtime Tokio.
    fn open_stream(&self) -> ChatStream;
}

/// Implémentation de production : le client HTTP Helix et EventSub.
pub struct HttpChatBackend {
    client: Arc<HttpTwitch>,
}

impl HttpChatBackend {
    pub fn new(client: Arc<HttpTwitch>) -> Self {
        Self { client }
    }
}

#[async_trait]
impl ChatBackend for HttpChatBackend {
    async fn badge_catalog(&self) -> Result<HashMap<String, String>, TwitchError> {
        Ok(self.client.fetch_image_catalog().await?.badge_map())
    }

    fn open_stream(&self) -> ChatStream {
        let subscriber: Arc<dyn ChatSubscriber> = self.client.clone();
        ChatStream::connect(EVENTSUB_WS_URL.to_string(), subscriber)
    }
}

/// Tâches du tchat en cours ; arrêtées quand la valeur est abandonnée.
pub(crate) struct ChatRuntime {
    pub(crate) serve: JoinHandle<()>,
    pub(crate) pump: JoinHandle<()>,
}

impl Drop for ChatRuntime {
    fn drop(&mut self) {
        self.serve.abort();
        self.pump.abort();
    }
}
