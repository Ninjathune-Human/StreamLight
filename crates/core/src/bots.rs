use std::collections::HashSet;

use crate::chat::ChatMessage;

#[derive(Debug, Clone, PartialEq)]
pub struct BotFilter {
    bots: HashSet<String>,
    hide: bool,
}

fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

impl BotFilter {
    pub fn new(community: Vec<String>, personal: Vec<String>) -> Self {
        let bots = community
            .iter()
            .chain(personal.iter())
            .map(|s| norm(s))
            .filter(|s| !s.is_empty())
            .collect();
        Self { bots, hide: false }
    }

    pub fn is_bot(&self, login: &str) -> bool {
        let l = norm(login);
        !l.is_empty() && self.bots.contains(&l)
    }

    pub fn set_hide(&mut self, hide: bool) {
        self.hide = hide;
    }

    pub fn visible(&self, m: &ChatMessage) -> bool {
        !(self.hide && self.is_bot(&m.login))
    }
}
