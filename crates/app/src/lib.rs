//! Coeur de l'application (sans Tauri) : relie le moteur, le client Twitch, le serveur de tchat
//! et la persistance. L'enveloppe Tauri (tâche 12b) n'est qu'un appel à `AppCore`, une commande
//! pour une méthode, avec les arguments et les sorties JSON de `dto`.
//!
//! Licence GPL-3.0-only : cette crate lie `studio-engine` (libobs).

pub mod boxart;
pub mod chat;
pub mod chat_gifs;
pub mod chat_images;
pub mod chat_load;
pub mod chat_overlay;
mod core;
pub mod dto;
pub mod error;
pub mod host;
pub mod net;
pub mod persist;
pub mod shortcuts;
pub mod theme_import;
pub mod update;

pub use crate::core::{
    AppCore, AppDeps, AppSettings, Clock, DEFAULT_BITRATE_KBPS, DEFAULT_CHAT_PORT, DEFAULT_INGEST_URL,
    DEFAULT_VIEWER_POLL,
};
pub use chat::{ChatBackend, HttpChatBackend};
pub use dto::*;
pub use error::CommandError;
pub use host::{production_core, AppHost, ConfigDto, CoreFactory, TWITCH_API_URL};
pub use net::lan_address;
pub use update::UpdateDto;
pub use persist::{default_scenes_path, Loaded, SceneFile};
