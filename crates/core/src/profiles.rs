//! Profils de stream Twitch : un nom, un titre, une catégorie et des tags, enregistrés dans `profils.json`.
//!
//! Les règles de validation (titre, tags) sont celles de l'API Twitch (`PATCH /helix/channels`) : titre de 140
//! caractères au plus ; 10 tags au plus, de 25 caractères au plus, sans espace ni caractère spécial.

use std::path::Path;

use serde::{Deserialize, Serialize};

pub const MAX_TITLE: usize = 140;
pub const MAX_TAGS: usize = 10;
pub const MAX_TAG_LEN: usize = 25;
pub const MAX_NAME: usize = 60;
/// Taille maximale du fichier lu (au-delà, il est jugé illisible).
const MAX_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileError {
    TitleTooLong,
    TagEmpty,
    TagInvalid,
    TagTooLong,
    TooManyTags,
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ProfileError::TitleTooLong => "Le titre dépasse 140 caractères.",
            ProfileError::TagEmpty => "Un tag ne peut pas être vide.",
            ProfileError::TagInvalid => "Un tag ne contient ni espace ni caractère spécial.",
            ProfileError::TagTooLong => "Un tag fait 25 caractères au plus.",
            ProfileError::TooManyTags => "Dix tags au plus.",
        })
    }
}

/// Catégorie Twitch d'un profil (identifiant, nom, adresse de la jaquette : une adresse, jamais une image).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub box_art_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub category: Option<Category>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileBook {
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub profiles: Vec<Profile>,
}

/// Le titre tient dans 140 caractères (comptés en caractères). Vide : accepté ici, mais jamais envoyé.
pub fn check_title(title: &str) -> Result<(), ProfileError> {
    if title.chars().count() > MAX_TITLE {
        return Err(ProfileError::TitleTooLong);
    }
    Ok(())
}

/// Tag rogné, vérifié : non vide, 25 caractères au plus, lettres et chiffres seulement.
pub fn normalize_tag(tag: &str) -> Result<String, ProfileError> {
    let t = tag.trim();
    if t.is_empty() {
        return Err(ProfileError::TagEmpty);
    }
    if t.chars().count() > MAX_TAG_LEN {
        return Err(ProfileError::TagTooLong);
    }
    if !t.chars().all(char::is_alphanumeric) {
        return Err(ProfileError::TagInvalid);
    }
    Ok(t.to_string())
}

/// Liste de tags vérifiés, doublons ignorés sans tenir compte de la casse (le premier est gardé), dix au plus.
pub fn normalize_tags(tags: &[String]) -> Result<Vec<String>, ProfileError> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let t = normalize_tag(tag)?;
        if out.iter().any(|o| o.to_lowercase() == t.to_lowercase()) {
            continue;
        }
        out.push(t);
    }
    if out.len() > MAX_TAGS {
        return Err(ProfileError::TooManyTags);
    }
    Ok(out)
}

pub fn valid_profile_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && n.chars().count() <= MAX_NAME && !n.chars().any(char::is_control)
}

impl ProfileBook {
    /// Identifiant neuf, jamais déjà pris : `p<n>`.
    pub fn new_id(&self) -> String {
        let max = self
            .profiles
            .iter()
            .filter_map(|p| p.id.strip_prefix('p').and_then(|n| n.parse::<u64>().ok()))
            .max()
            .unwrap_or(0);
        format!("p{}", max + 1)
    }

    /// Un autre profil (que `except`) porte déjà ce nom, majuscules et minuscules confondues.
    pub fn name_taken(&self, name: &str, except: Option<&str>) -> bool {
        let wanted = name.trim().to_lowercase();
        self.profiles.iter().any(|p| Some(p.id.as_str()) != except && p.name.trim().to_lowercase() == wanted)
    }

    /// `base` si libre, sinon `base 2`, `base 3`... Jamais plus de `MAX_NAME` caractères : la base est coupée pour
    /// que le suffixe tienne (un nom plus long serait écarté à la lecture suivante).
    pub fn unique_name(&self, base: &str) -> String {
        let fitted = |suffix: &str| -> String {
            let room = MAX_NAME.saturating_sub(suffix.chars().count());
            if base.chars().count() <= room {
                return format!("{base}{suffix}");
            }
            let head: String = base.chars().take(room).collect();
            format!("{}{suffix}", head.trim_end())
        };
        let first = fitted("");
        if !self.name_taken(&first, None) {
            return first;
        }
        let mut n = 2u32;
        loop {
            let candidate = fitted(&format!(" {n}"));
            if !self.name_taken(&candidate, None) {
                return candidate;
            }
            n += 1;
        }
    }

    pub fn find(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn active_profile(&self) -> Option<&Profile> {
        self.active.as_deref().and_then(|id| self.find(id))
    }

    /// Lit le fichier. Absent, trop gros ou illisible : livre vide. Un profil sans nom valable ou dont l'identifiant
    /// est déjà pris est retiré ; titre coupé à 140 caractères ; tags invalides et doublons retirés, dix au plus ;
    /// un profil actif inconnu est oublié.
    pub fn load(path: &Path) -> Self {
        let Ok(meta) = std::fs::metadata(path) else { return Self::default() };
        if meta.len() > MAX_FILE_BYTES {
            return Self::default();
        }
        let Ok(text) = std::fs::read_to_string(path) else { return Self::default() };
        let Ok(mut book) = serde_json::from_str::<ProfileBook>(&text) else { return Self::default() };
        let mut seen: Vec<String> = Vec::new();
        book.profiles.retain(|p| {
            if p.id.is_empty() || seen.contains(&p.id) || !valid_profile_name(&p.name) {
                return false;
            }
            seen.push(p.id.clone());
            true
        });
        for p in &mut book.profiles {
            p.name = p.name.trim().to_string();
            if check_title(&p.title).is_err() {
                p.title = p.title.chars().take(MAX_TITLE).collect();
            }
            let mut tags: Vec<String> = Vec::new();
            for t in &p.tags {
                if let Ok(t) = normalize_tag(t) {
                    if !tags.iter().any(|o| o.to_lowercase() == t.to_lowercase()) && tags.len() < MAX_TAGS {
                        tags.push(t);
                    }
                }
            }
            p.tags = tags;
        }
        if book.active.as_deref().is_some_and(|id| book.find(id).is_none()) {
            book.active = None;
        }
        book
    }

    /// Enregistre atomiquement (fichier temporaire voisin puis renommage).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(json.as_bytes())?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, path)
    }
}
