//! Transitions entre scènes : un dossier `<id>/` avec `transition.json`, une vidéo VP9 avec couche alpha et une
//! affiche. Ce module lit et contrôle les dossiers, et porte la séquence « volet démarré, coupe de la scène à
//! `cut_ms`, fin du volet » en logique pure (le temps vient de l'appelant) ; il ne lance rien.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use crate::theme::is_plain_file_name;

const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
/// Poids maximal de la vidéo d'une transition.
pub const MAX_VIDEO_BYTES: u64 = 8 * 1024 * 1024;
/// Durée maximale d'une transition (10 s) : au-delà, le manifeste est refusé.
pub const MAX_DURATION_MS: u32 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionDef {
    pub id: String,
    /// Nom en français.
    pub name: String,
    pub duration_ms: u32,
    /// Instant de la coupe de la scène, en millisecondes depuis le début de la vidéo.
    pub cut_ms: u32,
    /// Vidéo du volet. Pour une transition rendue par shader : la valeur réservée `shader:<effet>` (le `:` ne peut
    /// pas figurer dans un nom de fichier valide, voir `is_plain_file_name`) ; lire alors `shader()`.
    pub video: PathBuf,
    pub poster: Option<PathBuf>,
}

/// Préfixe réservé du champ `video` d'une transition shader.
const SHADER_PREFIX: &str = "shader:";
/// Valeur réservée du champ `video` de la transition intégrée « Glissement » (logique dans `slide`).
const SLIDE_VIDEO: &str = "slide:glissement";
/// Identifiant de la transition intégrée « Glissement ».
pub const SLIDE_ID: &str = "glissement";

impl TransitionDef {
    /// Identifiant de l'effet (dossier `shaders/<id>/`) qui dessine le volet ; `None` pour une transition vidéo.
    pub fn shader(&self) -> Option<&str> {
        self.video.to_str()?.strip_prefix(SHADER_PREFIX)
    }

    /// Vrai pour la transition intégrée « Glissement » (aucune vidéo ni effet : les éléments bougent).
    pub fn is_slide(&self) -> bool {
        self.video.to_str() == Some(SLIDE_VIDEO)
    }
}

#[derive(Deserialize)]
struct Names {
    fr: String,
}

#[derive(Deserialize)]
struct Manifest {
    schema: u32,
    id: String,
    name: Names,
    duration_ms: u32,
    cut_ms: u32,
    #[serde(default)]
    video: Option<String>,
    #[serde(default)]
    poster: Option<String>,
    /// `video` (par défaut) ou `shader`.
    #[serde(default)]
    render: Option<String>,
    #[serde(default)]
    effect: Option<String>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Lit et contrôle `dir/transition.json` et ses fichiers.
pub fn load_transition(dir: &Path) -> Result<TransitionDef, String> {
    let path = dir.join("transition.json");
    let meta = std::fs::metadata(&path).map_err(|_| "transition.json manquant".to_string())?;
    if meta.len() > MAX_MANIFEST_BYTES {
        return Err("manifeste trop gros".to_string());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("manifeste illisible : {e}"))?;
    let m: Manifest = serde_json::from_str(&text).map_err(|e| format!("manifeste invalide : {e}"))?;
    if m.schema != 1 {
        return Err(format!("schéma {} non pris en charge", m.schema));
    }
    if !valid_id(&m.id) {
        return Err(format!("identifiant « {} » invalide", m.id));
    }
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if folder != m.id {
        return Err(format!("le dossier « {folder} » ne porte pas l'identifiant « {} »", m.id));
    }
    if m.name.fr.trim().is_empty() || m.name.fr.chars().count() > 60 {
        return Err("nom français absent ou trop long".to_string());
    }
    if m.duration_ms == 0 || m.duration_ms > MAX_DURATION_MS || m.cut_ms == 0 || m.cut_ms >= m.duration_ms {
        return Err("durée ou instant de coupe hors bornes".to_string());
    }
    let shader = match m.render.as_deref() {
        None | Some("video") => None,
        Some("shader") => {
            let effect = m.effect.as_deref().ok_or_else(|| "effet de la transition shader absent".to_string())?;
            if !crate::theme::is_valid_id(effect) {
                return Err(format!("effet « {effect} » invalide"));
            }
            if m.video.is_some() {
                return Err("une transition shader n'a pas de vidéo".to_string());
            }
            Some(effect.to_string())
        }
        Some(other) => return Err(format!("mode de rendu « {other} » inconnu")),
    };
    let video = match (&shader, &m.video) {
        (Some(_), _) => None,
        (None, Some(v)) => Some(v),
        (None, None) => return Err("vidéo absente".to_string()),
    };
    for name in video.into_iter().chain(m.poster.as_ref()) {
        if !is_plain_file_name(name) {
            return Err(format!("nom de fichier « {name} » refusé"));
        }
        let meta = std::fs::metadata(dir.join(name)).map_err(|_| format!("fichier « {name} » manquant"))?;
        if !meta.is_file() || meta.len() > MAX_VIDEO_BYTES {
            return Err(format!("fichier « {name} » absent ou trop lourd"));
        }
    }
    Ok(TransitionDef {
        id: m.id,
        name: m.name.fr.trim().to_string(),
        duration_ms: m.duration_ms,
        cut_ms: m.cut_ms,
        video: match (&shader, video) {
            (Some(effect), _) => PathBuf::from(format!("{SHADER_PREFIX}{effect}")),
            (None, v) => v.map(|v| dir.join(v)).unwrap_or_default(),
        },
        poster: m.poster.as_ref().map(|p| dir.join(p)),
    })
}

/// Transitions livrées trouvées dans les dossiers donnés, triées par identifiant ; les invalides sont ignorées
/// et décrites dans `log`.
pub fn load_catalog(roots: &[PathBuf], log: &mut Vec<String>) -> Vec<TransitionDef> {
    let mut by_id = std::collections::BTreeMap::new();
    for root in roots {
        let Ok(read) = std::fs::read_dir(root) else { continue };
        let mut dirs: Vec<PathBuf> = read.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for dir in dirs {
            match load_transition(&dir) {
                Ok(t) => {
                    by_id.entry(t.id.clone()).or_insert(t);
                }
                Err(why) => log.push(format!("transition ignorée ({}) : {why}", dir.display())),
            }
        }
    }
    by_id.into_values().collect()
}

/// La transition intégrée « Glissement » : sortie 250 ms, coupe, entrée 350 ms (voir `slide`). Pas de dossier.
pub fn builtin_slide() -> TransitionDef {
    TransitionDef {
        id: SLIDE_ID.to_string(),
        name: "Glissement".to_string(),
        duration_ms: (crate::slide::EXIT_MS + crate::slide::ENTER_MS) as u32,
        cut_ms: crate::slide::EXIT_MS as u32,
        video: PathBuf::from(SLIDE_VIDEO),
        poster: None,
    }
}

/// Ajoute les transitions intégrées au code au catalogue lu sur disque (une seule fois chacune).
pub fn with_builtin(mut catalog: Vec<TransitionDef>) -> Vec<TransitionDef> {
    if !catalog.iter().any(|t| t.id == SLIDE_ID) {
        catalog.push(builtin_slide());
    }
    catalog
}

/// Réponse à une demande de changement de scène avec transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Aucun volet en cours : l'appelant le démarre ; la scène changera à `cut_ms`.
    Start,
    /// Un volet est en cours et n'a pas encore coupé : la scène visée est remplacée par la dernière demandée.
    Retarget,
    /// Le volet a déjà coupé : la scène demandée change aussitôt, sous le volet qui finit.
    CutNow,
}

/// Ce que la séquence demande à l'appelant à un instant donné.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Poll {
    /// Aucun volet.
    Idle,
    /// Volet en cours, rien à faire.
    Wait,
    /// Instant de la coupe : mettre cette scène à l'antenne.
    Cut(String),
    /// Le volet est terminé.
    Finished,
}

#[derive(Debug)]
struct Active {
    start: SystemTime,
    cut_at: Duration,
    end_at: Duration,
    target: String,
    cut_done: bool,
}

/// Séquence d'un volet : un seul à la fois, sans file d'attente.
#[derive(Debug, Default)]
pub struct Sequencer {
    active: Option<Active>,
}

impl Sequencer {
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Scène visée par le volet en cours et pas encore coupée.
    pub fn pending_target(&self) -> Option<&str> {
        self.active.as_ref().filter(|a| !a.cut_done).map(|a| a.target.as_str())
    }

    pub fn request(&mut self, target: String, def: &TransitionDef, now: SystemTime) -> Request {
        match &mut self.active {
            Some(a) if !a.cut_done => {
                a.target = target;
                Request::Retarget
            }
            Some(a) => {
                a.target = target;
                Request::CutNow
            }
            None => {
                self.active = Some(Active {
                    start: now,
                    cut_at: Duration::from_millis(u64::from(def.cut_ms)),
                    end_at: Duration::from_millis(u64::from(def.duration_ms)),
                    target,
                    cut_done: false,
                });
                Request::Start
            }
        }
    }

    pub fn poll(&mut self, now: SystemTime) -> Poll {
        let Some(a) = &mut self.active else { return Poll::Idle };
        let elapsed = now.duration_since(a.start).unwrap_or_default();
        if elapsed >= a.end_at {
            let cut = (!a.cut_done).then(|| a.target.clone());
            self.active = None;
            // Un volet qui finit sans avoir coupé (appels très espacés) coupe d'abord.
            return cut.map_or(Poll::Finished, Poll::Cut);
        }
        if !a.cut_done && elapsed >= a.cut_at {
            a.cut_done = true;
            return Poll::Cut(a.target.clone());
        }
        Poll::Wait
    }
}
