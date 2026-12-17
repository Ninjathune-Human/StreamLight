//! Entrées du shader du thème Faisceau : fonctions pures du temps. Rien ici ne touche au moteur graphique ;
//! le moteur lit ces valeurs à chaque image et les donne à l'effet.
//!
//! Les entrées ci-dessous restent calculées telles quelles ; le shader n'utilise plus que `sweep` (le ruban n'accélère ni
//! ne se resserre plus : voir docs/superpowers/specs/2026-12-17-faisceau-compositions-design.md).
//!
//! Compte à rebours : dans les dix dernières secondes, le ruban accélère de x1 à x3 (vitesse linéaire en
//! fonction du temps écoulé) et ses bandes se resserrent ; au zéro, un balayage unique de 1,2 s traverse l'écran,
//! puis le ruban reprend sa boucle normale.

use std::time::{Duration, SystemTime};

/// Durée de la phase d'accélération, avant le zéro.
pub const FINAL_SECONDS: f64 = 10.0;
/// Durée du balayage au zéro, en millisecondes.
pub const SWEEP_MS: u32 = 1200;
/// Vitesse ajoutée par seconde écoulée dans la phase finale : x1 au début, x3 à la fin.
const SPEED_SLOPE: f64 = 2.0 / FINAL_SECONDS;
/// Durée de la transition Faisceau, en millisecondes (le manifeste de la transition la répète).
pub const TRANSITION_MS: u32 = 1200;

/// Valeurs données au shader en plus du temps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShaderInputs {
    /// Secondes d'animation ajoutées au temps : intégrale de la vitesse supplémentaire.
    pub phase_offset: f32,
    /// Resserrement des bandes, de 0 (normal) à 1 (maximal).
    pub tighten: f32,
    /// Avancement du balayage de 0 à 1 ; -1 hors balayage.
    pub sweep: f32,
}

impl ShaderInputs {
    /// Aucun effet : pas de compte à rebours, compte non démarré, ou loin du zéro.
    pub const NEUTRAL: ShaderInputs = ShaderInputs { phase_offset: 0.0, tighten: 0.0, sweep: -1.0 };
}

/// Entrées du shader pour un compte à rebours de durée `duration` parti à `started` (`None` : non démarré).
/// Pur : le même instant donne toujours les mêmes valeurs, et le balayage ne tient qu'à l'écart au zéro (il ne
/// peut donc se produire qu'une fois par départ).
pub fn countdown_inputs(duration: Duration, started: Option<SystemTime>, now: SystemTime) -> ShaderInputs {
    let Some(started) = started else { return ShaderInputs::NEUTRAL };
    let Ok(elapsed) = now.duration_since(started) else { return ShaderInputs::NEUTRAL };
    let remaining = duration.as_secs_f64() - elapsed.as_secs_f64();
    // Temps écoulé dans la phase finale (une durée plus courte que dix secondes y entre dès le départ).
    let e = (FINAL_SECONDS - remaining).max(0.0);
    if remaining > FINAL_SECONDS {
        return ShaderInputs::NEUTRAL;
    }
    // Phase supplémentaire : intégrale de (vitesse - 1) = pente * e^2 / 2, bornée à la fin de la phase.
    let e_c = e.min(FINAL_SECONDS);
    let phase_offset = (SPEED_SLOPE * e_c * e_c / 2.0) as f32;
    if remaining > 0.0 {
        return ShaderInputs { phase_offset, tighten: (e_c / FINAL_SECONDS) as f32, sweep: -1.0 };
    }
    let since_zero = -remaining;
    let sweep_s = f64::from(SWEEP_MS) / 1000.0;
    if since_zero < sweep_s {
        let p = since_zero / sweep_s;
        ShaderInputs { phase_offset, tighten: (1.0 - p) as f32, sweep: p as f32 }
    } else {
        ShaderInputs { phase_offset, tighten: 0.0, sweep: -1.0 }
    }
}

/// Avancement de la transition à `elapsed` après son départ ; `None` quand elle est terminée (rien n'est dessiné).
pub fn transition_progress(elapsed: Duration, duration_ms: u32) -> Option<f32> {
    if duration_ms == 0 {
        return None;
    }
    let total = Duration::from_millis(u64::from(duration_ms));
    (elapsed < total).then(|| (elapsed.as_secs_f64() / total.as_secs_f64()) as f32)
}

/// Enchaînement entre deux compositions d'un même écran du thème Faisceau : ce qui efface la composition qui finit.
/// Réglage propre au thème Faisceau, valable pour ses trois scènes, enregistré à côté des scènes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Chain {
    /// Le faisceau de quatre bandes balaie l'écran (par défaut).
    #[default]
    Rubans,
    /// Un front de sable traverse l'écran avec le vent.
    Sable,
    /// Le soleil s'embrase et la lumière efface le dessin.
    Lumiere,
}

impl Chain {
    /// Les trois enchaînements, dans l'ordre du menu.
    pub const ALL: [Chain; 3] = [Chain::Rubans, Chain::Sable, Chain::Lumiere];

    /// Identifiant enregistré et échangé avec l'interface.
    pub fn id(self) -> &'static str {
        match self {
            Chain::Rubans => "rubans",
            Chain::Sable => "sable",
            Chain::Lumiere => "lumiere",
        }
    }

    /// Enchaînement d'un identifiant ; `None` s'il est inconnu.
    pub fn parse(id: &str) -> Option<Chain> {
        Chain::ALL.into_iter().find(|c| c.id() == id)
    }

    /// Valeur du réglage `chain` de la source native, puis de l'entrée `chain` du shader.
    pub fn shader_value(self) -> i64 {
        match self {
            Chain::Rubans => 0,
            Chain::Sable => 1,
            Chain::Lumiere => 2,
        }
    }
}

/// Lit l'enchaînement enregistré ; fichier absent, illisible ou inconnu : `Rubans`.
pub fn load_chain(path: &std::path::Path) -> Chain {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("chain").and_then(serde_json::Value::as_str).and_then(Chain::parse))
        .unwrap_or_default()
}

/// Enregistre l'enchaînement (fichier temporaire voisin puis renommage ; crée les dossiers).
pub fn save_chain(path: &std::path::Path, chain: Chain) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::json!({ "chain": chain.id() }).to_string())?;
    std::fs::rename(&tmp, path)
}

/// Mode du volet de la source native pour une transition rendue par l'effet Faisceau : 3 pour la transition Faisceau
/// (bandes géantes), 4 Rubans, 5 Vent de sable, 6 Éclat de soleil. Identifiant inconnu : 3.
pub fn transition_mode(id: &str) -> i64 {
    match id {
        "rubans" => 4,
        "sable" => 5,
        "lumiere" => 6,
        _ => 3,
    }
}
