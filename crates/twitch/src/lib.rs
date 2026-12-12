//! Client Twitch (modération, envoi de messages, réception du tchat, images).

pub mod auth;
pub mod catalog;
pub mod client;
pub mod eventsub;

pub use catalog::ImageCatalog;
pub use client::{HttpTwitch, StreamKey, TwitchApi, TwitchCategory, TwitchChannel, TwitchError, TwitchUser};
pub use eventsub::{
    parse_chat_event, parse_ws_message, ChatEvent, ChatStream, ChatSubscriber, ParseError, StreamConfig,
    SubFeed, SubSignal, WsEvent, EVENTSUB_WS_URL,
};
