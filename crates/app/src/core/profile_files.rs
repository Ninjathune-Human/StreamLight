//! Fichiers de réglages d'un profil et leur lecture complète en mémoire (au démarrage et au changement de profil).

use std::path::{Path, PathBuf};

use studio_core::scene::Scene;

use super::{missing_music, read_webcam_choice, read_webcam_images};
use crate::dto::ChatLayerDto;
use crate::persist::SceneFile;

/// Dossier des fichiers propres à un profil.
pub(crate) struct ProfileFiles {
    dir: PathBuf,
}

impl ProfileFiles {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub(crate) fn scenes(&self) -> PathBuf {
        self.dir.join("scenes.json")
    }

    /// Choix de caméra.
    pub(crate) fn webcam(&self) -> PathBuf {
        self.dir.join("webcam.json")
    }

    /// Réglages d'image de la webcam par caméra (absent quand tout est neutre).
    pub(crate) fn image(&self) -> PathBuf {
        self.dir.join("image-webcam.json")
    }

    /// Tchat à l'antenne : boîte et taille du texte.
    pub(crate) fn chat_layer(&self) -> PathBuf {
        self.dir.join("tchat.json")
    }

    pub(crate) fn alerts(&self) -> PathBuf {
        self.dir.join("alertes.json")
    }

    /// Enchaînement du thème Faisceau.
    pub(crate) fn chain(&self) -> PathBuf {
        self.dir.join("enchainement.json")
    }
}

/// Réglages d'un profil lus en mémoire.
pub(crate) struct LoadedProfile {
    pub(crate) scenes: Vec<Scene>,
    pub(crate) warning: Option<String>,
    pub(crate) webcam_pref: Option<String>,
    pub(crate) webcam_images: std::collections::BTreeMap<String, studio_core::webcam_image::WebcamImage>,
    pub(crate) chat_layer: ChatLayerDto,
    pub(crate) chat_text_scale: u32,
    pub(crate) alert_enabled: bool,
    pub(crate) theme_chain: studio_core::shader::Chain,
}

/// Lit tous les réglages d'un profil. N'écrit que les scènes, quand la lecture les a migrées ou complétées.
pub(crate) fn load_profile(files: &ProfileFiles, output_size: (u32, u32), music_dir: &Path) -> LoadedProfile {
    let webcam_pref = read_webcam_choice(&files.webcam());
    let webcam_images = read_webcam_images(&files.image());
    let theme_chain = studio_core::shader::load_chain(&files.chain());
    let alert_enabled = std::fs::read_to_string(files.alerts())
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("sub").and_then(serde_json::Value::as_bool))
        .unwrap_or(true);
    let chat_text = std::fs::read_to_string(files.chat_layer()).ok();
    let chat_layer = chat_text
        .as_deref()
        .and_then(|t| serde_json::from_str::<ChatLayerDto>(t).ok())
        .and_then(|l| l.sanitized().ok())
        .unwrap_or(ChatLayerDto::DEFAULT);
    // Taille du texte : absente, illisible ou ancienne version du fichier : 100 ; trop grande ou trop petite : bornée.
    let chat_text_scale = chat_text
        .as_deref()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok())
        .and_then(|v| v.get("textScale").and_then(serde_json::Value::as_f64))
        .and_then(studio_core::chat::clamp_text_scale)
        .unwrap_or(studio_core::chat::TEXT_SCALE_DEFAULT);

    let scene_file = SceneFile::new(files.scenes());
    let mut loaded = scene_file.load();
    // Anciens calques de texte sans taille : taille calculée pour reproduire l'affichage d'avant, enregistrée tout de suite.
    if crate::text_preview::migrate_sizes(&mut loaded.scenes, output_size) {
        studio_engine::diag::info("scènes : taille des textes calculée pour les anciens calques");
        // Réécrit seulement un fichier existant : les scènes livrées d'un premier lancement ne créent rien sur le disque.
        loaded.ids_added = loaded.ids_added || scene_file.path().is_file();
    }
    // Une musique dont le fichier a disparu n'est pas une erreur : avertissement dans le bandeau et ligne de journal.
    let missing = missing_music(&loaded.scenes, music_dir);
    if !missing.is_empty() {
        for m in &missing {
            studio_engine::diag::warn(&format!("musique « {} » introuvable (scène « {} »)", m.1, m.0));
        }
        let list = missing.iter().map(|(scene, file)| format!("« {file} » (scène « {scene} »)")).collect::<Vec<_>>().join(", ");
        let note = format!("Musique introuvable : {list}. Ajoutez-la de nouveau dans le menu Musique de la scène.");
        loaded.warning = Some(match loaded.warning.take() {
            Some(w) => format!("{w} {note}"),
            None => note,
        });
    }
    if loaded.migrated {
        // Version 1 migrée : réécrite tout de suite en version 2 (l'ancien fichier est gardé à côté).
        studio_engine::diag::info("scènes : fichier de version 1 migré (Pause et fonds ajoutés)");
    }
    if loaded.migrated || loaded.ids_added {
        // Les identifiants attribués à la lecture sont enregistrés tout de suite : ils ne changent plus ensuite.
        let _ = scene_file.save(&loaded.scenes);
    }

    LoadedProfile {
        scenes: loaded.scenes,
        warning: loaded.warning,
        webcam_pref,
        webcam_images,
        chat_layer,
        chat_text_scale,
        alert_enabled,
        theme_chain,
    }
}
