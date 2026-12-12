//! Alerte de sub : un dossier `<id>/` avec `alerte.json`, une vidéo WebM VP9 avec couche alpha (et sa piste audio) et
//! une affiche. Ce module lit le manifeste, choisit le pseudo à afficher, dessine l'image du cartouche (pseudo et
//! mention, en lettres 5 x 7 de la page de référence) et porte la séquence « vidéo démarrée, pseudo posé, pseudo
//! retiré, fin » avec file d'attente, en logique pure (le temps vient de l'appelant) ; il ne lance rien.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use crate::theme::is_plain_file_name;

const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
/// Poids maximal de la vidéo d'une alerte.
pub const MAX_VIDEO_BYTES: u64 = 8 * 1024 * 1024;
/// Durée maximale d'une alerte (30 s) : au-delà, le manifeste est refusé.
pub const MAX_DURATION_MS: u32 = 30_000;
/// Alertes en attente au plus ; les suivantes sont abandonnées.
pub const MAX_QUEUE: usize = 20;
/// Pause entre deux alertes.
pub const GAP: Duration = Duration::from_millis(300);
/// Longueur maximale d'un pseudo affiché (celle d'un nom Twitch).
pub const MAX_NICK_CHARS: usize = 25;
/// Longueur maximale de la mention (elle doit tenir dans le cartouche, à 6 gros pixels par lettre).
pub const MAX_MENTION_CHARS: usize = 28;
/// Pseudo fictif de l'essai.
pub const TEST_NICK: &str = "PSEUDO_TEST";
/// Mention de l'essai et des nouveaux abonnements.
pub const TEST_MENTION: &str = "NOUVEAU SUB";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Grid {
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct GridRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertDef {
    pub id: String,
    /// Nom en français.
    pub name: String,
    pub duration_ms: u32,
    /// Instant de pose du pseudo, en millisecondes depuis le démarrage de la vidéo (horloge de StreamLight).
    pub name_on_ms: u32,
    /// Instant de retrait du pseudo.
    pub name_off_ms: u32,
    /// Grille de gros pixels de la vidéo (240 x 135).
    pub grid: Grid,
    /// Rectangle du cartouche sur cette grille.
    pub rect: GridRect,
    pub video: PathBuf,
    pub poster: Option<PathBuf>,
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
    name_on_ms: u32,
    name_off_ms: u32,
    grid: Grid,
    rect: GridRect,
    video: String,
    #[serde(default)]
    poster: Option<String>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Lit et contrôle `dir/alerte.json` et ses fichiers.
pub fn load_alert(dir: &Path) -> Result<AlertDef, String> {
    let path = dir.join("alerte.json");
    let meta = std::fs::metadata(&path).map_err(|_| "alerte.json manquant".to_string())?;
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
    if m.duration_ms == 0 || m.duration_ms > MAX_DURATION_MS || m.name_on_ms == 0 || m.name_on_ms >= m.name_off_ms || m.name_off_ms >= m.duration_ms {
        return Err("durée ou instants du pseudo hors bornes".to_string());
    }
    if m.grid.w == 0 || m.grid.h == 0 || m.grid.w > 1920 || m.grid.h > 1080 {
        return Err("grille hors bornes".to_string());
    }
    let r = m.rect;
    if r.w == 0 || r.h == 0 || r.x + r.w > m.grid.w || r.y + r.h > m.grid.h {
        return Err("cartouche hors de la grille".to_string());
    }
    for name in std::iter::once(&m.video).chain(m.poster.as_ref()) {
        if !is_plain_file_name(name) {
            return Err(format!("nom de fichier « {name} » refusé"));
        }
        let meta = std::fs::metadata(dir.join(name)).map_err(|_| format!("fichier « {name} » manquant"))?;
        if !meta.is_file() || meta.len() > MAX_VIDEO_BYTES {
            return Err(format!("fichier « {name} » absent ou trop lourd"));
        }
    }
    Ok(AlertDef {
        id: m.id,
        name: m.name.fr.trim().to_string(),
        duration_ms: m.duration_ms,
        name_on_ms: m.name_on_ms,
        name_off_ms: m.name_off_ms,
        grid: m.grid,
        rect: m.rect,
        video: dir.join(&m.video),
        poster: m.poster.as_ref().map(|p| dir.join(p)),
    })
}

/// Où l'alerte se pose dans la sortie : un cadre au rapport de la grille, contenu et centré (jamais rogné), dont un
/// gros pixel vaut `cell` pixels réels (8 en 16/9 et en 21/9, 6 en 4/3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub cell: u32,
}

impl Frame {
    /// Cadre d'une grille dans un canevas : le plus grand gros pixel entier qui tient, la grille centrée.
    pub fn for_canvas(canvas: (u32, u32), grid: Grid) -> Frame {
        let cell = (canvas.0 / grid.w.max(1)).min(canvas.1 / grid.h.max(1)).max(1);
        let (w, h) = (grid.w * cell, grid.h * cell);
        Frame { x: canvas.0.saturating_sub(w) / 2, y: canvas.1.saturating_sub(h) / 2, w, h, cell }
    }

    /// Rectangle du cartouche en pixels du canevas : (x, y, largeur, hauteur).
    pub fn rect_px(&self, rect: GridRect) -> (u32, u32, u32, u32) {
        (self.x + rect.x * self.cell, self.y + rect.y * self.cell, rect.w * self.cell, rect.h * self.cell)
    }
}

// ---- Le pseudo ----------------------------------------------------------------------------------------------------

/// Lettres 5 x 7 de la page de référence : 35 cases, `#` pour un gros pixel, de gauche à droite et de haut en bas.
fn glyph(ch: char) -> Option<&'static str> {
    Some(match ch {
        ' ' => "",
        '0' => ".###.#...##..###.#.###..##...#.###.",
        '1' => "..#...##....#....#....#....#...###.",
        '2' => ".###.#...#....#...#...#...#...#####",
        '3' => "####.....#....#.###.....#....#####.",
        '4' => "...#...##..#.#.#..#.#####...#....#.",
        '5' => "######....####.....#....##...#.###.",
        '6' => ".###.#....#....####.#...##...#.###.",
        '7' => "#####....#...#...#....#....#....#..",
        '8' => ".###.#...##...#.###.#...##...#.###.",
        '9' => ".###.#...##...#.####....#....#.###.",
        'A' => ".###.#...##...#######...##...##...#",
        'B' => "####.#...##...#####.#...##...#####.",
        'C' => ".###.#...##....#....#....#...#.###.",
        'D' => "####.#...##...##...##...##...#####.",
        'E' => "######....#....####.#....#....#####",
        'F' => "######....#....####.#....#....#....",
        'G' => ".###.#...##....#.####...##...#.###.",
        'H' => "#...##...##...#######...##...##...#",
        'I' => "#####..#....#....#....#....#..#####",
        'J' => "..###...#....#....#....#.#..#..##..",
        'K' => "#...##..#.#.#..##...#.#..#..#.#...#",
        'L' => "#....#....#....#....#....#....#####",
        'M' => "#...###.###.#.##.#.##...##...##...#",
        'N' => "#...###..##.#.##..###...##...##...#",
        'O' => ".###.#...##...##...##...##...#.###.",
        'P' => "####.#...##...#####.#....#....#....",
        'Q' => ".###.#...##...##...##.#.##..#..##.#",
        'R' => "####.#...##...#####.#.#..#..#.#...#",
        'S' => ".#####....#.....###.....#....#####.",
        'T' => "#####..#....#....#....#....#....#..",
        'U' => "#...##...##...##...##...##...#.###.",
        'V' => "#...##...##...##...##...#.#.#...#..",
        'W' => "#...##...##...##.#.##.#.###.###...#",
        'X' => "#...##...#.#.#...#...#.#.#...##...#",
        'Y' => "#...##...#.#.#...#....#....#....#..",
        'Z' => "#####....#...#...#...#...#....#####",
        '_' => "..............................#####",
        '!' => "..#....#....#....#....#.........#..",
        _ => return None,
    })
}

fn in_table(ch: char) -> bool {
    glyph(ch).is_some()
}

/// Capitales de la table ; les caractères hors table sont omis. Accents : pas de table, donc omis (le repli sur
/// l'identifiant les évite dans les noms d'affichage).
fn keep_table(text: &str) -> String {
    text.chars().map(|c| c.to_ascii_uppercase()).filter(|c| in_table(*c)).collect()
}

/// Pseudo à afficher : le nom d'affichage en capitales s'il ne contient que des caractères de la table, sinon
/// l'identifiant (login) ; un caractère encore inconnu est omis. 25 caractères au plus ; jamais vide.
pub fn display_nick(display_name: &str, login: &str) -> String {
    let display = display_name.trim();
    let from_display = !display.is_empty() && display.chars().all(|c| in_table(c.to_ascii_uppercase()) && c.is_ascii());
    let raw = if from_display { display } else { login.trim() };
    let nick: String = keep_table(raw).trim().chars().take(MAX_NICK_CHARS).collect();
    if nick.is_empty() { "ANONYME".to_string() } else { nick }
}

/// Mention en capitales de la table, 28 caractères au plus.
pub fn display_mention(text: &str) -> String {
    keep_table(text).trim().chars().take(MAX_MENTION_CHARS).collect()
}

/// Nature d'un sub annoncé par Twitch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubKind {
    /// Nouvel abonné (hors cadeau : le cadeau est annoncé une fois, par son donateur).
    New,
    /// Réabonnement avec message : nombre de mois cumulés.
    Resub { months: u32 },
    /// Subs offerts : nombre de subs de ce don ; `anonymous` si le donateur est masqué.
    Gift { total: u32, anonymous: bool },
}

/// Un sub reçu de Twitch, avant mise en forme : noms bruts (vides si inconnus).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubNotice {
    pub display_name: String,
    pub login: String,
    pub kind: SubKind,
}

impl SubNotice {
    /// Pseudo et mention prêts pour le dessin : `NOUVEAU SUB`, `RESUB n MOIS`, `n SUBS OFFERTS` (`1 SUB OFFERT`).
    /// Un donateur anonyme (ou sans nom) devient `ANONYME`.
    pub fn request(&self) -> Request {
        let anonymous = matches!(self.kind, SubKind::Gift { anonymous: true, .. });
        let nick = if anonymous { "ANONYME".to_string() } else { display_nick(&self.display_name, &self.login) };
        let mention = match self.kind {
            SubKind::New => "NOUVEAU SUB".to_string(),
            SubKind::Resub { months } => format!("RESUB {months} MOIS"),
            SubKind::Gift { total: 1, .. } => "1 SUB OFFERT".to_string(),
            SubKind::Gift { total, .. } => format!("{total} SUBS OFFERTS"),
        };
        Request { nick, mention: display_mention(&mention) }
    }
}

/// Gros pixels par point du pseudo : 3 jusqu'à 9 caractères, 2 jusqu'à 14, 1 au-delà.
pub fn nick_scale(chars: usize) -> u32 {
    match chars {
        0..=9 => 3,
        10..=14 => 2,
        _ => 1,
    }
}

/// Image du cartouche : RGBA, `width` x `height` pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

const NIGHT: [u8; 3] = [0x17, 0x10, 0x2b];
const EDGE: [u8; 3] = [0x8a, 0x3d, 0xff];
const NICK: [u8; 3] = [0xff, 0xe8, 0x3a];
const NICK_SHADOW: [u8; 3] = [0xff, 0x7a, 0x1a];
const MENTION: [u8; 3] = [0x29, 0xe6, 0xff];

/// Grille de gros pixels du cartouche (RGB), `w` x `h`.
struct Grid3 {
    w: u32,
    h: u32,
    px: Vec<[u8; 3]>,
}

impl Grid3 {
    fn fill(&mut self, x: i64, y: i64, w: i64, h: i64, c: [u8; 3]) {
        for yy in y.max(0)..(y + h).min(i64::from(self.h)) {
            for xx in x.max(0)..(x + w).min(i64::from(self.w)) {
                self.px[(yy as u32 * self.w + xx as u32) as usize] = c;
            }
        }
    }

    /// Un texte en lettres 5 x 7 à la taille `e`, avec une ombre d'un gros pixel (`shadow`).
    fn write(&mut self, text: &str, x: i64, y: i64, e: i64, color: [u8; 3], shadow: Option<[u8; 3]>) {
        let mut dots = Vec::new();
        for (n, ch) in text.chars().enumerate() {
            let Some(g) = glyph(ch) else { continue };
            for (k, c) in g.bytes().enumerate() {
                if c == b'#' {
                    dots.push((x + n as i64 * 6 * e + (k as i64 % 5) * e, y + (k as i64 / 5) * e));
                }
            }
        }
        if let Some(s) = shadow {
            for &(a, b) in &dots {
                self.fill(a + 1, b + 1, e, e, s);
            }
        }
        for &(a, b) in &dots {
            self.fill(a, b, e, e, color);
        }
    }
}

/// Largeur en gros pixels d'un texte à la taille `e`.
fn text_width(chars: usize, e: i64) -> i64 {
    chars as i64 * 6 * e - e
}

/// Le cartouche tel que le dessine `cartouche(nom, ligne)` de la page de référence : fond `#17102b`, filet `#8a3dff`,
/// pseudo `#ffe83a` ombré `#ff7a1a`, mention `#29e6ff`, centrés. `nick` et `mention` sont déjà ceux de
/// `display_nick` et `display_mention`. Rendu à `cell` pixels par gros pixel, directement (aucune mise à l'échelle).
pub fn render_card(nick: &str, mention: &str, rect: GridRect, grid: Grid, cell: u32) -> Image {
    let mut g = Grid3 { w: rect.w, h: rect.h, px: vec![NIGHT; (rect.w * rect.h) as usize] };
    let (rw, rh) = (i64::from(rect.w), i64::from(rect.h));
    g.fill(1, 1, rw - 2, rh - 2, EDGE);
    g.fill(2, 2, rw - 4, rh - 4, NIGHT);
    let (nick, mention): (String, String) = (keep_table(nick), keep_table(mention));
    let chars = nick.chars().count();
    let e = i64::from(nick_scale(chars));
    let (gw, rx) = (i64::from(grid.w), i64::from(rect.x));
    // Centré sur la grille entière : x = arrondi de (grille / 2 - largeur / 2), le demi arrondi vers le haut (comme Math.round).
    let centre = |w: i64| (gw - w + 1).div_euclid(2) - rx;
    let h = 7 * e;
    g.write(&nick, centre(text_width(chars, e)), 6 + (21 - h + 1).div_euclid(2), e, NICK, Some(NICK_SHADOW));
    g.write(&mention, centre(text_width(mention.chars().count(), 1)), 33, 1, MENTION, None);
    let (width, height) = (rect.w * cell, rect.h * cell);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let c = g.px[((y / cell) * rect.w + x / cell) as usize];
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    Image { width, height, rgba }
}

// ---- La séquence --------------------------------------------------------------------------------------------------

/// Une alerte demandée : pseudo et mention déjà prêts pour le dessin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub nick: String,
    pub mention: String,
}

/// Instants d'une alerte, tirés du manifeste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    pub name_on: Duration,
    pub name_off: Duration,
    pub end: Duration,
}

impl Timing {
    pub fn of(def: &AlertDef) -> Timing {
        Timing {
            name_on: Duration::from_millis(u64::from(def.name_on_ms)),
            name_off: Duration::from_millis(u64::from(def.name_off_ms)),
            end: Duration::from_millis(u64::from(def.duration_ms)),
        }
    }
}

/// Ce que la séquence demande à l'appelant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Démarrer la vidéo (son compris) ; l'appelant prépare l'image du pseudo.
    Start(Request),
    /// Poser l'image du pseudo (sous la vidéo).
    ShowName,
    /// Retirer l'image du pseudo.
    HideName,
    /// L'alerte est terminée.
    End,
}

#[derive(Debug)]
struct Active {
    start: SystemTime,
    shown: bool,
    hidden: bool,
}

/// Séquence des alertes : une seule à la fois, les suivantes en file d'attente (20 au plus), 300 ms entre deux.
#[derive(Debug)]
pub struct Sequencer {
    enabled: bool,
    queue: VecDeque<Request>,
    active: Option<Active>,
    /// Instant avant lequel aucune nouvelle alerte ne démarre.
    free_at: Option<SystemTime>,
}

impl Default for Sequencer {
    fn default() -> Self {
        Sequencer { enabled: true, queue: VecDeque::new(), active: None, free_at: None }
    }
}

impl Sequencer {
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Interrupteur : coupé, les déclenchements sont ignorés, les alertes en attente abandonnées, et l'alerte en cours
    /// se termine.
    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
        if !on {
            self.queue.clear();
        }
    }

    /// Alerte en cours ou en attente.
    pub fn is_busy(&self) -> bool {
        self.active.is_some() || !self.queue.is_empty()
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Demande une alerte ; faux si elle est ignorée (interrupteur coupé, file pleine).
    pub fn trigger(&mut self, req: Request) -> bool {
        if !self.enabled || self.queue.len() >= MAX_QUEUE {
            return false;
        }
        self.queue.push_back(req);
        true
    }

    /// Le moteur n'a pas pu démarrer l'alerte qui vient de partir : elle est abandonnée, la suivante peut partir.
    pub fn abort(&mut self) {
        self.active = None;
    }

    pub fn poll(&mut self, now: SystemTime, timing: &Timing) -> Vec<Step> {
        let mut steps = Vec::new();
        if let Some(a) = &mut self.active {
            let elapsed = now.duration_since(a.start).unwrap_or_default();
            // Un tic très en retard saute le pseudo qui ne serait plus à sa place, au lieu de le poser pour l'ôter aussitôt.
            if !a.shown && !a.hidden && elapsed >= timing.name_on && elapsed < timing.name_off {
                a.shown = true;
                steps.push(Step::ShowName);
            }
            if !a.hidden && elapsed >= timing.name_off {
                a.hidden = true;
                if a.shown {
                    steps.push(Step::HideName);
                }
            }
            if elapsed >= timing.end {
                steps.push(Step::End);
                self.free_at = Some(a.start + timing.end + GAP);
                self.active = None;
            }
            return steps;
        }
        if self.free_at.is_some_and(|t| now < t) {
            return steps;
        }
        if let Some(req) = self.queue.pop_front() {
            self.active = Some(Active { start: now, shown: false, hidden: false });
            self.free_at = None;
            steps.push(Step::Start(req));
        }
        steps
    }
}
