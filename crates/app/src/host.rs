//! `AppHost` : ce que l'enveloppe Tauri tient en état. Il possède le fichier de configuration et le
//! coeur (`AppCore`), construit le coeur dès que la configuration est complète (au lancement, ou
//! après la saisie du premier lancement) et enchaîne les démarrages qui suivent la connexion
//! (tchat de l'iPad, relevé des spectateurs).
//!
//! Tout est testable sans Tauri : l'enveloppe ne fait que déléguer ici.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use studio_core::config::{Config, ConfigError};
use studio_engine::StreamEngine;
use studio_twitch::auth::KeyringStore;
use studio_twitch::HttpTwitch;

use crate::chat::HttpChatBackend;
use crate::core::{AppCore, AppDeps};
use crate::dto::{ChatPairingDto, LoginPollDto, LevelsDto, LoginState, MicrophonesDto, ScreensDto, VoiceOutputsDto, StatusDto, EtatDto, WebcamsDto};
use crate::error::CommandError;
use crate::persist::default_scenes_path;

/// Serveur de l'API Twitch (Helix) de production.
pub const TWITCH_API_URL: &str = "https://api.twitch.tv";

/// Construit le coeur à partir de la configuration (moteur, client Twitch, coffre). Une erreur
/// (moteur de diffusion qui ne démarre pas) est montrée telle quelle à l'interface.
pub type CoreFactory = Box<dyn Fn(Config) -> Result<AppCore, CommandError> + Send + Sync>;

/// Assemblage de production autour d'un moteur donné : client Twitch réel (sans session, elle vient
/// de la connexion), tchat réel, coffre du système (Windows Credential Manager) et scènes dans le
/// dossier de configuration. Ne fait aucun accès réseau.
pub fn production_core(
    config: Config,
    engine: Box<dyn StreamEngine + Send>,
) -> Result<AppCore, CommandError> {
    production_core_with(config, engine, None)
}

/// Comme `production_core`, avec l'enregistreur des raccourcis clavier globaux des scènes (celui du plugin de l'enveloppe Tauri).
pub fn production_core_with(
    config: Config,
    engine: Box<dyn StreamEngine + Send>,
    global_shortcuts: Option<Arc<dyn crate::global_shortcuts::GlobalShortcuts>>,
) -> Result<AppCore, CommandError> {
    let scenes_path = default_scenes_path().ok_or_else(|| {
        CommandError::new("configuration", "Le système n'indique aucun dossier de configuration.")
    })?;
    let twitch = Arc::new(HttpTwitch::new(
        TWITCH_API_URL.to_string(),
        config.client_id.clone(),
        String::new(),
        String::new(),
        String::new(),
    ));
    let chat = Arc::new(HttpChatBackend::new(twitch.clone()));
    let store = Arc::new(KeyringStore::default());
    let mut deps = AppDeps::new(engine, twitch, chat, store, config, scenes_path);
    deps.global_shortcuts = global_shortcuts;
    Ok(AppCore::new(deps))
}

/// Plus longue valeur acceptée pour l'identifiant client.
const MAX_CLIENT_ID: usize = 100;
/// Plus long nom de chaîne Twitch.
const MAX_LOGIN: usize = 25;

/// Configuration montrée à l'interface. `configured` vaut faux tant que l'identifiant client ou la
/// chaîne manque : l'interface affiche alors le formulaire du premier lancement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigDto {
    pub client_id: String,
    pub channel_login: String,
    pub configured: bool,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub warning: Option<String>,
}

struct HostState {
    config: Option<Config>,
    core: Option<Arc<AppCore>>,
    /// Erreur de construction du coeur au lancement (le moteur n'a pas démarré).
    problem: Option<CommandError>,
    warning: Option<String>,
}

pub struct AppHost {
    config_path: PathBuf,
    factory: CoreFactory,
    /// Avertissement permanent (version de développement avec moteur simulé).
    dev_notice: Option<String>,
    state: Mutex<HostState>,
    activated: AtomicBool,
    /// Identifiant de scène demandé par une adresse `streamlight://scene/<id>` et pas encore montré.
    pending_scene: Mutex<Option<String>>,
    /// Mise à jour de l'application : indépendante de la configuration Twitch.
    updater: Arc<crate::update::Updater>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn invalid(message: &str) -> CommandError {
    CommandError::new("configuration_invalide", message)
}

fn not_configured() -> CommandError {
    CommandError::new(
        "configuration",
        "Renseignez d'abord l'identifiant client Twitch et le nom de la chaîne.",
    )
}

/// Identifiant client : lettres et chiffres seulement (identifiant public d'une application Twitch).
fn clean_client_id(raw: &str) -> Result<String, CommandError> {
    let id = raw.trim();
    if id.is_empty() {
        return Err(invalid("L'identifiant client Twitch est obligatoire."));
    }
    if id.chars().count() > MAX_CLIENT_ID || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(invalid(
            "L'identifiant client ne contient que des lettres et des chiffres (copiez-le depuis la console Twitch).",
        ));
    }
    Ok(id.to_string())
}

/// Nom de la chaîne : minuscules, chiffres et tiret bas (forme des identifiants de connexion Twitch).
/// Message de `deja_configure` : où est le fichier et comment revoir le formulaire du premier lancement.
fn already_configured_message(path: &std::path::Path) -> String {
    format!(
        "La configuration est déjà enregistrée dans {}. Pour la changer, fermez l'application, supprimez ce fichier puis relancez-la : le formulaire du premier lancement reparaîtra.",
        path.display()
    )
}

fn clean_login(raw: &str) -> Result<String, CommandError> {
    let login = raw.trim().trim_start_matches('@').to_lowercase();
    if login.is_empty() {
        return Err(invalid("Le nom de la chaîne Twitch est obligatoire."));
    }
    if login.chars().count() > MAX_LOGIN
        || !login.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(invalid(
            "Le nom de la chaîne ne contient que des lettres, des chiffres et des tirets bas (25 caractères au plus).",
        ));
    }
    Ok(login)
}

impl AppHost {
    /// Lit la configuration ; si elle est complète, construit le coeur tout de suite.
    pub fn new(config_path: PathBuf, factory: CoreFactory, dev_notice: Option<String>) -> Self {
        let mut state = HostState { config: None, core: None, problem: None, warning: None };
        match Config::load_from(&config_path) {
            Ok(Some(c)) if !c.client_id.trim().is_empty() && !c.channel_login.trim().is_empty() => {
                match factory(c.clone()) {
                    Ok(core) => state.core = Some(Arc::new(core)),
                    Err(e) => state.problem = Some(e),
                }
                state.config = Some(c);
            }
            // Fichier présent mais incomplet : le formulaire est prérempli avec ce qui existe.
            Ok(Some(c)) => state.config = Some(c),
            Ok(None) => {}
            Err(ConfigError::Corrupt { .. }) => {
                state.warning = Some(
                    "Le fichier de configuration était illisible : saisissez de nouveau les informations."
                        .to_string(),
                );
            }
            Err(_) => {
                state.warning = Some(
                    "Le fichier de configuration n'a pas pu être lu : saisissez de nouveau les informations."
                        .to_string(),
                );
            }
        }
        let source: Arc<dyn crate::update::UpdateSource> = match crate::update::HttpSource::new() {
            Ok(s) => Arc::new(s),
            Err(_) => Arc::new(crate::update::NoSource),
        };
        let updater = Arc::new(crate::update::Updater::new(
            crate::update::CURRENT_VERSION,
            config_path.with_file_name("update"),
            source,
            Arc::new(crate::update::InstallerLauncher),
        ));
        Self {
            config_path,
            factory,
            dev_notice,
            state: Mutex::new(state),
            activated: AtomicBool::new(false),
            pending_scene: Mutex::new(None),
            updater,
        }
    }

    /// Une adresse de scène reçue (arguments de la ligne de commande de ce processus ou d'un second, transmis par
    /// l'instance unique). Retient la demande et rend vrai s'il y en avait une valide ; une adresse
    /// `streamlight:` mal formée est ignorée avec une ligne au journal. Les autres arguments (le relancement
    /// `/R` de l'installateur n'en a aucun) ne sont jamais une demande.
    pub fn scene_url_received(&self, args: &[String]) -> bool {
        // L'adresse du tchat est valide : elle se traite ailleurs (`chat_url_received`), sans avertissement.
        let chat = crate::shortcuts::chat_url_in_args(args);
        let is_ours = |a: &String| a.trim().to_ascii_lowercase().starts_with(&format!("{}:", crate::shortcuts::SCHEME));
        match crate::shortcuts::scene_url_in_args(args) {
            Some(id) => {
                *lock(&self.pending_scene) = Some(id);
                true
            }
            None => {
                if !chat && args.iter().any(is_ours) {
                    studio_engine::diag::warn("raccourci : adresse streamlight:// ignorée (seule scene/<identifiant> est acceptée)");
                }
                false
            }
        }
    }

    /// Un événement du raccourci clavier global d'une scène (appui ou relâchement). Chaque appui retient la demande
    /// exactement comme une adresse `streamlight://scene/<id>` reçue, et rend vrai : l'enveloppe prévient alors
    /// l'interface, qui la prend par `take_scene_request`. Un relâchement ne demande rien. Windows enregistre le
    /// raccourci sans répétition automatique : aucun filtre ici, un appui maintenu n'en envoie qu'un.
    pub fn scene_shortcut_event(&self, scene_id: &str, pressed: bool) -> bool {
        if !pressed {
            return false;
        }
        *lock(&self.pending_scene) = Some(scene_id.to_string());
        true
    }

    /// Commande `get_scene_shortcut_refusals`.
    pub fn shortcut_refusals(&self) -> Result<Vec<String>, CommandError> {
        Ok(self.core()?.shortcut_refusals())
    }

    /// Commande `set_scene_shortcuts_suspended`.
    pub fn set_shortcuts_suspended(&self, suspended: bool) -> Result<(), CommandError> {
        self.core()?.set_shortcuts_suspended(suspended);
        Ok(())
    }

    /// Vrai si les arguments portent l'adresse `streamlight://tchat` (touche du tchat) : rien n'est retenu, l'enveloppe
    /// prévient l'interface, qui fait ce que fait l'interrupteur de la ligne Tchat. Au lancement, elle n'est pas appelée.
    pub fn chat_url_received(&self, args: &[String]) -> bool {
        crate::shortcuts::chat_url_in_args(args)
    }

    /// Commande `take_scene_request` : le nom de la scène demandée par une adresse reçue, une seule fois. Une
    /// scène inconnue n'est qu'une ligne au journal. Sans coeur (premier lancement), la demande attend.
    pub fn take_scene_request(&self) -> Option<String> {
        let core = self.core().ok()?;
        let id = lock(&self.pending_scene).take()?;
        let name = core.scene_name_for_id(&id);
        if name.is_none() {
            studio_engine::diag::warn(&format!("raccourci : scène inconnue « {id} », demande ignorée"));
        }
        name
    }

    /// La mise à jour : l'enveloppe lance sa recherche périodique.
    pub fn updater(&self) -> Arc<crate::update::Updater> {
        self.updater.clone()
    }

    /// Commande `get_update`.
    pub fn get_update(&self) -> crate::update::UpdateDto {
        self.updater.state(self.is_streaming())
    }

    /// Commande `check_update` : recherche à la main, avec son résultat.
    pub async fn check_update(&self) -> crate::update::UpdateDto {
        let outcome = self.updater.check().await;
        let mut dto = self.get_update();
        dto.check = Some(outcome.as_str().to_string());
        dto
    }

    /// Commande `install_update` : `on_exit` quitte l'application une fois l'installateur lancé (l'aperçu natif disparaît avant la fenêtre).
    pub fn install_update(self: &Arc<Self>, on_exit: Arc<dyn Fn() + Send + Sync>) -> Result<(), CommandError> {
        let probe = self.clone();
        let quitter = self.clone();
        self.updater.install(
            Arc::new(move || probe.is_streaming()),
            Arc::new(move || {
                if let Ok(core) = quitter.core() {
                    core.native_preview_detach();
                }
                on_exit();
            }),
        )
    }

    /// Le coeur, ou l'erreur à montrer (configuration absente, moteur qui n'a pas démarré).
    /// Vrai pendant un démarrage ou une diffusion (faux tant que rien n'est configuré).
    pub fn is_streaming(&self) -> bool {
        lock(&self.state).core.as_ref().is_some_and(|c| c.is_streaming())
    }

    pub fn core(&self) -> Result<Arc<AppCore>, CommandError> {
        let s = lock(&self.state);
        if let Some(c) = &s.core {
            return Ok(c.clone());
        }
        Err(s.problem.clone().unwrap_or_else(not_configured))
    }

    /// Commande `get_config`.
    pub fn get_config(&self) -> ConfigDto {
        let s = lock(&self.state);
        let (client_id, channel_login) = s
            .config
            .as_ref()
            .map(|c| (c.client_id.clone(), c.channel_login.clone()))
            .unwrap_or_default();
        ConfigDto {
            client_id,
            channel_login,
            configured: s.core.is_some() || s.problem.is_some(),
            warning: s.warning.clone(),
        }
    }

    /// Commande `set_config { clientId, channelLogin }` : valide, construit le coeur, enregistre
    /// (dans cet ordre : un moteur qui ne démarre pas ne laisse aucun fichier), puis lance les
    /// démarrages d'arrière-plan. N'est permise qu'une fois : changer d'identifiant demande de
    /// relancer l'application (le client Twitch et le serveur de tchat sont construits avec).
    pub async fn set_config(
        self: &Arc<Self>,
        client_id: String,
        channel_login: String,
    ) -> Result<(), CommandError> {
        let config = Config { client_id: clean_client_id(&client_id)?, channel_login: clean_login(&channel_login)? };
        {
            let mut s = lock(&self.state);
            if s.core.is_some() || s.problem.is_some() {
                return Err(CommandError::new("deja_configure", already_configured_message(&self.config_path)));
            }
            let core = (self.factory)(config.clone())?;
            config.save_to(&self.config_path).map_err(|_| {
                CommandError::new("enregistrement", "La configuration n'a pas pu être enregistrée sur le disque.")
            })?;
            s.core = Some(Arc::new(core));
            s.config = Some(config);
            s.warning = None;
        }
        self.activate().await;
        Ok(())
    }

    /// Commande `update_config { clientId, channelLogin }` : modifie la configuration déjà
    /// enregistrée. Refusée pendant un direct ; si l'identifiant change, la connexion Twitch est
    /// coupée (jeton effacé). Renvoie vrai si la connexion a été coupée.
    pub async fn update_config(&self, client_id: String, channel_login: String) -> Result<bool, CommandError> {
        let config = Config { client_id: clean_client_id(&client_id)?, channel_login: clean_login(&channel_login)? };
        let core = self.core()?;
        let logged_out = core.update_config(config.clone()).await?;
        config.save_to(&self.config_path).map_err(|_| {
            CommandError::new("enregistrement", "La configuration n'a pas pu être enregistrée sur le disque.")
        })?;
        lock(&self.state).config = Some(config);
        Ok(logged_out)
    }

    /// Démarrages qui suivent le lancement ou la première configuration : relevé des spectateurs
    /// (une seule fois) et tchat de l'iPad si l'utilisateur est déjà connecté. À appeler depuis
    /// un runtime Tokio. Sans coeur, ne fait rien.
    pub async fn activate(self: &Arc<Self>) {
        let Ok(core) = self.core() else { return };
        if self.activated.swap(true, Ordering::SeqCst) {
            return;
        }
        // Le moteur reçoit la scène que l'interface affiche, et les comptes à rebours se mettent à jour chaque seconde.
        core.apply_initial_scene();
        drop(core.spawn_countdown_tick(Duration::from_secs(1)));
        drop(core.spawn_transition_tick(Duration::from_millis(20)));
        drop(core.spawn_alert_tick(Duration::from_millis(20)));
        drop(core.spawn_sub_alerts());
        drop(core.spawn_chat_overlay());
        drop(core.spawn_profile_sender());
        drop(core.spawn_chat_load_poll(crate::chat_load::POLL_EVERY));
        // La tâche de relevé vit autant que le processus.
        drop(core.spawn_viewer_poll(core.settings().viewer_poll_interval));
        if core.get_status().await.logged_in {
            // Un échec (port occupé, pas de réseau local) est signalé à l'ouverture du panneau iPad.
            let _ = core.start_chat().await;
        }
    }

    /// Commande `list_webcams`.
    pub fn list_webcams(&self) -> Result<WebcamsDto, CommandError> {
        Ok(self.core()?.list_webcams())
    }

    /// Commande `set_output_format`.
    pub fn set_output_format(&self, format: &str) -> Result<(), CommandError> {
        self.core()?.set_output_format(format)
    }

    /// Commande `set_encoding`.
    pub fn set_encoding(&self, encoding: &str) -> Result<(), CommandError> {
        self.core()?.set_encoding(encoding)
    }

    /// Commande `set_video_output`.
    pub fn set_video_output(&self, video: studio_core::format::VideoOutput) -> Result<(), CommandError> {
        self.core()?.set_video_output(video)
    }

    /// Commande `list_screens`.
    pub fn list_screens(&self) -> Result<ScreensDto, CommandError> {
        Ok(self.core()?.list_screens())
    }

    /// Commande `set_screen`.
    pub fn set_screen(&self, id: Option<String>) -> Result<(), CommandError> {
        self.core()?.set_screen(id)
    }

    /// Commande `set_webcam_image`.
    pub fn set_webcam_image(&self, brightness: i32, contrast: i32, warmth: i32, tint: i32) -> Result<(), CommandError> {
        self.core()?.set_webcam_image(brightness, contrast, warmth, tint)
    }

    /// Commande `set_webcam`.
    pub fn set_webcam(&self, name: Option<String>) -> Result<(), CommandError> {
        self.core()?.set_webcam(name)
    }

    /// Commande `list_microphones`.
    pub fn list_microphones(&self) -> Result<MicrophonesDto, CommandError> {
        Ok(self.core()?.list_microphones())
    }

    /// Commande `set_microphone`.
    pub fn set_microphone(&self, name: Option<String>) -> Result<(), CommandError> {
        self.core()?.set_microphone(name)
    }

    /// Commande `list_voice_outputs`.
    pub fn list_voice_outputs(&self) -> Result<VoiceOutputsDto, CommandError> {
        Ok(self.core()?.list_voice_outputs())
    }

    /// Commande `set_voice_output`.
    pub fn set_voice_output(&self, name: Option<String>) -> Result<(), CommandError> {
        self.core()?.set_voice_output(name)
    }

    /// Commande `set_muted`.
    pub fn set_muted(&self, channel: crate::dto::ChannelDto, muted: bool) -> Result<(), CommandError> {
        self.core()?.set_muted(channel, muted);
        Ok(())
    }

    /// Commande `get_levels`.
    pub fn get_levels(&self) -> Result<LevelsDto, CommandError> {
        Ok(self.core()?.get_levels())
    }

    /// Commande `list_themes`.
    pub fn list_themes(&self) -> Result<Vec<crate::dto::ThemeDto>, CommandError> {
        Ok(self.core()?.list_themes())
    }

    /// Commande `import_background { path }` : l'import (copie, décompression) tourne hors du fil asynchrone.
    pub async fn import_background(&self, path: String) -> Result<crate::dto::ThemeDto, CommandError> {
        let core = self.core()?;
        tokio::task::spawn_blocking(move || core.import_background(std::path::Path::new(&path)))
            .await
            .map_err(|_| CommandError::new("import", "Import impossible : le traitement a été interrompu."))?
    }

    /// Commande `list_music`.
    pub fn list_music(&self) -> Result<Vec<String>, CommandError> {
        Ok(self.core()?.list_music())
    }

    /// Commande `add_music { paths }` : la copie tourne hors du fil asynchrone.
    pub async fn add_music(&self, paths: Vec<std::path::PathBuf>) -> Result<(), CommandError> {
        let core = self.core()?;
        tokio::task::spawn_blocking(move || core.add_music(&paths))
            .await
            .map_err(|_| CommandError::new("musique", "Ajout impossible : le traitement a été interrompu."))?
    }

    /// Commande `remove_music { file, scene }` ; `discard` (Corbeille) est fourni par `src-tauri`.
    pub async fn remove_music(&self, file: String, scene: String, discard: fn(&std::path::Path) -> bool) -> Result<(), CommandError> {
        let core = self.core()?;
        tokio::task::spawn_blocking(move || core.remove_music(&file, &scene, discard))
            .await
            .map_err(|_| CommandError::new("musique", "Suppression impossible : le traitement a été interrompu."))?
    }

    /// Commande `get_chat_layer` : la boîte et la taille du texte.
    pub fn get_chat_layer_full(&self) -> Result<crate::dto::ChatLayerFullDto, CommandError> {
        Ok(self.core()?.get_chat_layer_full())
    }

    /// Commande `set_chat_layer { layer }` : la boîte et, si elle est donnée, la taille du texte.
    pub fn set_chat_layer_full(&self, layer: crate::dto::ChatLayerFullDto) -> Result<(), CommandError> {
        self.core()?.set_chat_layer_full(layer)
    }

    /// Commande `get_chat_layer`.
    pub fn get_chat_layer(&self) -> Result<crate::dto::ChatLayerDto, CommandError> {
        Ok(self.core()?.get_chat_layer())
    }

    /// Commande `set_chat_layer { shown, x, y, w, h }`.
    pub fn set_chat_layer(&self, layer: crate::dto::ChatLayerDto) -> Result<(), CommandError> {
        self.core()?.set_chat_layer(layer)
    }

    /// Commande `get_sub_alert`.
    pub fn get_sub_alert(&self) -> Result<crate::dto::SubAlertDto, CommandError> {
        Ok(self.core()?.get_sub_alert())
    }

    /// Commande `set_sub_alert { enabled }`.
    pub fn set_sub_alert(&self, enabled: bool) -> Result<(), CommandError> {
        self.core()?.set_sub_alert(enabled)
    }

    /// Commande `test_sub_alert`.
    pub fn test_sub_alert(&self) -> Result<(), CommandError> {
        self.core()?.test_sub_alert()
    }

    /// Commande `get_theme_chain`.
    pub fn get_theme_chain(&self) -> Result<crate::dto::ThemeChainDto, CommandError> {
        Ok(self.core()?.get_theme_chain())
    }

    /// Commande `set_theme_chain { chain }`.
    pub fn set_theme_chain(&self, chain: &str) -> Result<(), CommandError> {
        self.core()?.set_theme_chain(chain)
    }

    /// Commande `get_pause_mute`.
    pub fn get_pause_mute(&self) -> Result<crate::dto::PauseMuteDto, CommandError> {
        Ok(self.core()?.get_pause_mute())
    }

    /// Commande `set_pause_mute { enabled }`.
    pub fn set_pause_mute(&self, enabled: bool) -> Result<(), CommandError> {
        self.core()?.set_pause_mute(enabled)
    }

    /// Commande `get_status`. Le coeur parle des fichiers (`warning`) ; la version de développement
    /// y ajoute que le moteur est simulé.
    pub async fn get_status(&self) -> Result<StatusDto, CommandError> {
        let mut status = self.core()?.get_status().await;
        if let Some(notice) = &self.dev_notice {
            status.warning = Some(match status.warning.take() {
                Some(w) => format!("{notice} {w}"),
                None => notice.clone(),
            });
        }
        Ok(status)
    }

    /// Réponse de la commande `get_status` : `get_status`, l'encodage et la sortie vidéo.
    pub async fn get_etat(&self) -> Result<EtatDto, CommandError> {
        let status = self.get_status().await?;
        let core = self.core()?;
        Ok(EtatDto { status, encoding: core.encoding().id().to_string(), video: core.video_output() })
    }

    /// Commande `login_poll` : une fois connecté, le tchat de l'iPad démarre en arrière-plan.
    pub async fn login_poll(&self) -> Result<LoginPollDto, CommandError> {
        let core = self.core()?;
        let reply = core.login_poll().await?;
        if reply.state == LoginState::Done {
            tokio::spawn(async move {
                let _ = core.start_chat().await;
            });
        }
        Ok(reply)
    }

    /// Commande `chat_pairing` : démarre le tchat s'il ne l'est pas (idempotent) et renvoie
    /// l'adresse et le code QR ; les erreurs gardent leur code (`non_connecte`, `tchat_port`...).
    pub async fn chat_pairing(&self) -> Result<ChatPairingDto, CommandError> {
        self.core()?.start_chat().await
    }
}
