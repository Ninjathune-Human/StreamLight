//! Parties pures de l'affichage natif du programme : journal des tailles et échelle d'un élément.
//! La partie qui touche à libobs est dans `obs.rs` (Windows seulement).

/// Échelle horizontale d'un élément de scène : -1 retourne l'image (miroir). Avec des bornes en
/// `ScaleInner`, libobs 32.1 conserve le signe de l'échelle et garde l'élément à sa place dans
/// sa boîte (`calculate_bounds_data`, « Makes the item stay in-place in the box if flipped »).
pub fn item_scale(mirror: bool) -> (f32, f32) {
    (if mirror { -1.0 } else { 1.0 }, 1.0)
}

/// Limite le journal des redimensionnements de la fenêtre native : une ligne au plus par intervalle,
/// et la dernière taille n'est jamais perdue (`flush` à la fermeture).
#[derive(Debug, Default)]
pub struct SizeLog {
    last: Option<std::time::Instant>,
    pending: Option<(u32, u32)>,
}

impl SizeLog {
    pub const INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);

    /// Note une taille ; rend `Some(taille)` quand il faut écrire une ligne maintenant.
    pub fn note(&mut self, now: std::time::Instant, width: u32, height: u32) -> Option<(u32, u32)> {
        let due = self.last.is_none_or(|t| now.duration_since(t) >= Self::INTERVAL);
        if due {
            self.last = Some(now);
            self.pending = None;
            Some((width, height))
        } else {
            self.pending = Some((width, height));
            None
        }
    }

    /// Dernière taille non écrite, s'il y en a une.
    pub fn flush(&mut self) -> Option<(u32, u32)> {
        self.last = None;
        self.pending.take()
    }
}
