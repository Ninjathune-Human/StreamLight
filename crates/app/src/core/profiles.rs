//! Profils de stream Twitch : commandes, enregistrement dans `profils.json` et envoi à Twitch.
//!
//! Chaque modification du profil actif est enregistrée aussitôt, puis envoyée à Twitch (`PATCH /helix/channels`).
//! Un échec d'envoi n'annule jamais l'enregistrement et ne bloque jamais le démarrage du direct. Aucun message
//! ne reprend le corps d'une réponse de Twitch tel quel : seule sa raison est lue, jamais un jeton.

use studio_core::profiles::{
    check_title, normalize_tags, valid_profile_name, Category, Profile, ProfileBook, ProfileError, MAX_TITLE,
};

use super::*;

/// Nombre maximal de profils.
const MAX_PROFILES: usize = 50;
/// Identifiants essayés au plus pour un nouveau profil : au-delà, aucune place ne se libérera (dossier des profils
/// illisible, ou fichier à sa place).
const FRESH_ID_TRIES: usize = 1000;

/// État du dernier envoi (jamais enregistré).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) enum ProfileState {
    #[default]
    Idle,
    Sending,
    Sent(u64),
    Failed { kind: &'static str, message: String },
}

fn profile_dto(p: &Profile) -> ProfileDto {
    ProfileDto {
        id: p.id.clone(),
        name: p.name.clone(),
        title: p.title.clone(),
        category: p.category.as_ref().map(|c| CategoryDto { id: c.id.clone(), name: c.name.clone(), box_art_url: c.box_art_url.clone() }),
        tags: p.tags.clone(),
    }
}

fn unknown() -> CommandError {
    CommandError::new("profil_inconnu", "Ce profil n'existe pas.")
}

/// Changement de profil demandé pendant un démarrage ou un direct.
pub(super) fn switch_refused() -> CommandError {
    CommandError::new("profil_en_direct", "Changement de profil hors direct.")
}

fn no_active() -> CommandError {
    CommandError::new("aucun_profil", "Aucun profil n'est actif : choisissez ou créez un profil.")
}

fn too_many() -> CommandError {
    CommandError::new("trop_de_profils", "Cinquante profils au plus.")
}

fn folder_missing() -> CommandError {
    CommandError::new("profil_introuvable", "Le dossier de ce profil est introuvable.")
}

fn save_failed() -> CommandError {
    CommandError::new("enregistrement", "Le profil n'a pas pu être enregistré sur le disque.")
}

/// Cause en clair d'un échec d'envoi : (genre, message).
fn failure(e: &TwitchError) -> (&'static str, String) {
    match e {
        TwitchError::Unauthorized => ("relogin", "Reconnexion requise : l'autorisation de régler la chaîne manque.".to_string()),
        TwitchError::RateLimited { retry_after_secs } => {
            ("other", format!("Twitch limite les requêtes, réessayez dans {retry_after_secs} s."))
        }
        TwitchError::Other(m) if m.starts_with("réseau") => ("offline", "Twitch injoignable.".to_string()),
        TwitchError::Other(m) if m.starts_with("HTTP 400") => ("refused", refusal(m)),
        TwitchError::Other(_) => ("other", "Twitch a renvoyé une erreur.".to_string()),
    }
}

/// Raison d'un refus 400, lue dans le champ `message` du corps JSON ; tout autre contenu est ignoré.
fn refusal(m: &str) -> String {
    let reason = m
        .split_once(" : ")
        .and_then(|(_, body)| serde_json::from_str::<serde_json::Value>(body).ok())
        .and_then(|v| v.get("message").and_then(|s| s.as_str()).map(str::to_string));
    match reason {
        Some(r) => {
            let short: String = r.chars().take(100).collect();
            let low = r.to_lowercase();
            if low.contains("tag") {
                format!("tag refusé par Twitch ({short}).")
            } else if low.contains("title") {
                format!("titre refusé par Twitch ({short}).")
            } else {
                format!("demande refusée par Twitch ({short}).")
            }
        }
        None => "demande refusée par Twitch.".to_string(),
    }
}

impl AppCore {
    fn profiles_snapshot(&self) -> ProfilesDto {
        let book = lock(&self.profiles);
        let status = match &*lock(&self.profile_status) {
            ProfileState::Idle => ProfileStatusDto { state: "idle".into(), at: None, kind: None, message: None },
            ProfileState::Sending => ProfileStatusDto { state: "sending".into(), at: None, kind: None, message: None },
            ProfileState::Sent(at) => ProfileStatusDto { state: "sent".into(), at: Some(*at), kind: None, message: None },
            ProfileState::Failed { kind, message } => {
                ProfileStatusDto { state: "failed".into(), at: None, kind: Some((*kind).to_string()), message: Some(message.clone()) }
            }
        };
        ProfilesDto { active: book.active.clone(), profiles: book.profiles.iter().map(profile_dto).collect(), status }
    }

    /// Commande `list_profiles`.
    pub fn list_profiles(&self) -> ProfilesDto {
        self.profiles_snapshot()
    }

    fn save_profiles(&self, book: &ProfileBook) -> Result<(), CommandError> {
        if self.profiles_protected {
            studio_engine::diag::warn("profils : profils.json illisible, rien n'est enregistré");
            return Err(save_failed());
        }
        book.save(&self.profiles_path).map_err(|e| {
            studio_engine::diag::warn(&format!("profils : enregistrement impossible ({e})"));
            save_failed()
        })
    }

    /// Modifie le profil actif sous le verrou, puis l'enregistre.
    fn edit_active(&self, f: impl FnOnce(&mut Profile) -> Result<(), CommandError>) -> Result<(), CommandError> {
        self.edit_profile(None, f)
    }

    /// Modifie le profil `id` (`None` : l'actif) sous le verrou, puis l'enregistre.
    fn edit_profile(&self, id: Option<&str>, f: impl FnOnce(&mut Profile) -> Result<(), CommandError>) -> Result<(), CommandError> {
        let mut book = lock(&self.profiles);
        let id = id.map(str::to_string).or_else(|| book.active.clone()).ok_or_else(no_active)?;
        let profile = book.profiles.iter_mut().find(|p| p.id == id).ok_or_else(no_active)?;
        f(profile)?;
        let snapshot = book.clone();
        drop(book);
        self.save_profiles(&snapshot)
    }

    /// Identifiant neuf : ni dans le livre, ni à une place déjà prise dans `profils/`. Une place est libre seulement
    /// si le système dit qu'il n'y a rien (`NotFound`) : un dossier laissé par un profil que le livre ne connaît plus,
    /// ou une place illisible, n'est jamais écrasé ni repris.
    fn fresh_id(&self, book: &ProfileBook) -> Result<String, CommandError> {
        let first: u64 = book.new_id().strip_prefix('p').and_then(|n| n.parse().ok()).unwrap_or(1);
        for n in (first..).take(FRESH_ID_TRIES) {
            let id = format!("p{n}");
            let free = matches!(
                std::fs::symlink_metadata(studio_core::profile_dirs::profile_dir(&self.data_dir, &id)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound
            );
            if free && book.find(&id).is_none() {
                return Ok(id);
            }
        }
        studio_engine::diag::warn("profils : aucune place libre pour le dossier d'un nouveau profil");
        Err(save_failed())
    }

    /// Commande `create_profile` : « Nouveau profil », au dossier vide (scènes livrées, réglages par défaut), dont les
    /// champs Twitch reprennent ceux de la chaîne. Hors direct, il devient actif comme un profil choisi, puis il est
    /// envoyé (rien tant que le titre est vide). En direct, il est seulement créé : ni activé, ni envoyé.
    pub async fn create_profile(&self) -> Result<ProfilesDto, CommandError> {
        let (id, activated) = {
            let turn = self.switch_lock.lock().await;
            let (id, snapshot) = {
                let mut book = lock(&self.profiles);
                if book.profiles.len() >= MAX_PROFILES {
                    return Err(too_many());
                }
                let id = self.fresh_id(&book)?;
                studio_core::profile_dirs::create_profile_dir(&self.data_dir, &id).map_err(|e| {
                    studio_engine::diag::warn(&format!("profils : dossier du nouveau profil non créé ({e})"));
                    save_failed()
                })?;
                let name = book.unique_name("Nouveau profil");
                book.profiles.push(Profile { id: id.clone(), name, title: String::new(), category: None, tags: Vec::new() });
                (id, book.clone())
            };
            self.save_profiles(&snapshot)?;
            let activated = match self.switch_to(&turn, &id) {
                Ok(()) => true,
                // Un direct est en cours, ou vient de commencer : le profil reste à choisir plus tard.
                Err(e) if e.code == switch_refused().code => false,
                Err(e) => return Err(e),
            };
            (id, activated)
        };
        let prefilled = self.prefill_from_channel(&id).await;
        if activated {
            if !prefilled {
                self.push_profile().await;
            } else if lock(&self.profiles).active.as_deref() == Some(id.as_str()) {
                // La chaîne est déjà réglée ainsi : rien à renvoyer.
                *lock(&self.profile_status) = ProfileState::Idle;
            }
        }
        Ok(self.profiles_snapshot())
    }

    /// Remplit le profil `id` (vide) avec titre, catégorie et tags de la chaîne ; faux si rien n'a pu être repris.
    async fn prefill_from_channel(&self, id: &str) -> bool {
        let Ok(channel) = self.authed_raw(|t| t.get_channel()).await else { return false };
        let title: String = channel.title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty() || check_title(&title).is_err() {
            return false;
        }
        let valid: Vec<String> = channel.tags.iter().filter(|t| studio_core::profiles::normalize_tag(t).is_ok()).cloned().collect();
        let mut tags = normalize_tags(&valid).unwrap_or_default();
        tags.truncate(studio_core::profiles::MAX_TAGS);
        let category = if channel.game_id.trim().is_empty() || channel.game_name.trim().is_empty() {
            None
        } else {
            // La lecture de la chaîne ne donne pas la jaquette : la recherche par nom la retrouve (sans elle, pastille neutre).
            let art = match self.authed_raw(|t| t.search_categories(&channel.game_name)).await {
                Ok(found) => found.into_iter().find(|c| c.id == channel.game_id).map(|c| c.box_art_url).unwrap_or_default(),
                Err(_) => String::new(),
            };
            Some(Category { id: channel.game_id.clone(), name: channel.game_name.clone(), box_art_url: art })
        };
        self.edit_profile(Some(id), |p| {
            p.title = title;
            p.tags = tags;
            p.category = category;
            Ok(())
        })
        .is_ok()
    }

    /// Vrai quand le dernier envoi a échoué faute de réseau ou de droit : un nouvel essai a un sens.
    pub(super) fn profile_send_pending(&self) -> bool {
        matches!(&*lock(&self.profile_status), ProfileState::Failed { kind: "offline" | "relogin", .. })
    }

    /// Commande `select_profile { id }`, hors direct seulement : tout le profil est appliqué (`switch_to`), puis il
    /// règle la chaîne tout de suite. Les changements se suivent un à un.
    pub async fn select_profile(&self, id: &str) -> Result<ProfilesDto, CommandError> {
        {
            let turn = self.switch_lock.lock().await;
            self.switch_to(&turn, id)?;
        }
        self.push_profile().await;
        Ok(self.profiles_snapshot())
    }

    /// Change de profil, `switch_lock` tenu par l'appelant : le profil est lu en entier, installé
    /// (`install_profile`), puis il devient actif. Un direct ou un dossier introuvable laisse tout en l'état.
    fn switch_to(&self, _turn: &tokio::sync::MutexGuard<'_, ()>, id: &str) -> Result<(), CommandError> {
        if self.is_streaming() {
            return Err(switch_refused());
        }
        if lock(&self.profiles).find(id).is_none() {
            return Err(unknown());
        }
        let dir = studio_core::profile_dirs::profile_dir(&self.data_dir, id);
        if !dir.is_dir() {
            return Err(folder_missing());
        }
        let files = ProfileFiles::new(dir);
        let size = lock(&self.output_format).size();
        let loaded = load_profile(&files, size, &self.music_dir);
        self.install_profile(files, loaded, self.displayed_scene_id())?;
        let mut book = lock(&self.profiles);
        // L'actif désigne toujours un profil du livre (la suppression attend `switch_lock`).
        if book.find(id).is_none() {
            return Err(unknown());
        }
        book.active = Some(id.to_string());
        let snapshot = book.clone();
        drop(book);
        self.save_profiles(&snapshot)
    }

    /// Identifiant de la scène à l'antenne.
    fn displayed_scene_id(&self) -> Option<String> {
        let book = lock(&self.book);
        let current = book.current.as_ref()?;
        book.scenes.iter().find(|s| &s.name == current).map(|s| s.id.clone())
    }

    /// Commande `rename_profile { id, name }`.
    pub async fn rename_profile(&self, id: &str, name: &str) -> Result<ProfilesDto, CommandError> {
        let mut book = lock(&self.profiles);
        if book.find(id).is_none() {
            return Err(unknown());
        }
        if !valid_profile_name(name) {
            return Err(CommandError::new("nom_invalide", "Le nom d'un profil fait entre 1 et 60 caractères."));
        }
        if book.name_taken(name, Some(id)) {
            return Err(CommandError::new("nom_pris", "Un autre profil porte déjà ce nom."));
        }
        if let Some(p) = book.profiles.iter_mut().find(|p| p.id == id) {
            p.name = name.trim().to_string();
        }
        let snapshot = book.clone();
        drop(book);
        self.save_profiles(&snapshot)?;
        Ok(self.profiles_snapshot())
    }

    /// Commande `duplicate_profile { id }` : copie « <nom> copie » du profil et de son dossier (les scènes gardent
    /// leurs identifiants), qui ne devient pas active.
    pub async fn duplicate_profile(&self, id: &str) -> Result<ProfilesDto, CommandError> {
        let _turn = self.switch_lock.lock().await;
        let new_id = {
            let book = lock(&self.profiles);
            if book.find(id).is_none() {
                return Err(unknown());
            }
            if book.profiles.len() >= MAX_PROFILES {
                return Err(too_many());
            }
            self.fresh_id(&book)?
        };
        {
            // Aucune retouche ne s'écrit pendant la copie.
            let _files = lock(&self.profile_files);
            studio_core::profile_dirs::copy_profile_dir(&self.data_dir, id, &new_id).map_err(|e| {
                studio_engine::diag::warn(&format!("profils : dossier non copié ({e})"));
                if e.kind() == std::io::ErrorKind::NotFound {
                    folder_missing()
                } else {
                    save_failed()
                }
            })?;
        }
        let snapshot = {
            let mut book = lock(&self.profiles);
            let source = book.find(id).cloned().ok_or_else(unknown)?;
            let copy_name: String = format!("{} copie", source.name).chars().take(studio_core::profiles::MAX_NAME).collect();
            let name = book.unique_name(&copy_name);
            book.profiles.push(Profile { id: new_id, name, ..source });
            book.clone()
        };
        self.save_profiles(&snapshot)?;
        Ok(self.profiles_snapshot())
    }

    /// Commande `delete_profile { id }` : le profil actif est refusé ; sinon le profil et son dossier sont supprimés,
    /// direct ou pas, puisque rien ne change à l'antenne.
    pub async fn delete_profile(&self, id: &str) -> Result<ProfilesDto, CommandError> {
        let _turn = self.switch_lock.lock().await;
        let snapshot = {
            let mut book = lock(&self.profiles);
            if book.find(id).is_none() {
                return Err(unknown());
            }
            if book.active.as_deref() == Some(id) {
                return Err(CommandError::new("profil_actif", "Choisis un autre profil avant de supprimer celui-ci."));
            }
            book.profiles.retain(|p| p.id != id);
            book.clone()
        };
        self.save_profiles(&snapshot)?;
        // Le profil n'est plus dans le livre : un dossier resté là ne sera jamais repris (`fresh_id`).
        if let Err(e) = studio_core::profile_dirs::remove_profile_dir(&self.data_dir, id) {
            studio_engine::diag::warn(&format!("profils : dossier non supprimé ({e})"));
        }
        Ok(self.profiles_snapshot())
    }

    /// Commande `set_profile_title { title }` : enregistré dans le profil actif, puis envoyé.
    pub async fn set_profile_title(&self, title: &str) -> Result<ProfilesDto, CommandError> {
        let title = title.replace(['\r', '\n'], " ");
        let title = title.trim();
        check_title(title).map_err(|_| CommandError::new("titre_invalide", format!("Le titre fait {MAX_TITLE} caractères au plus.")))?;
        self.edit_active(|p| {
            p.title = title.to_string();
            Ok(())
        })?;
        self.push_profile().await;
        Ok(self.profiles_snapshot())
    }

    /// Commande `set_profile_category { category }` (`None` : aucune catégorie).
    pub async fn set_profile_category(&self, category: Option<CategoryDto>) -> Result<ProfilesDto, CommandError> {
        let category = match category {
            None => None,
            Some(c) => {
                let valid = !c.id.is_empty()
                    && c.id.len() <= 40
                    && c.id.chars().all(|ch| ch.is_ascii_alphanumeric())
                    && !c.name.trim().is_empty()
                    && c.name.chars().count() <= 100
                    && !c.name.chars().any(char::is_control)
                    && (c.box_art_url.is_empty() || crate::boxart::allowed_url(&c.box_art_url));
                if !valid {
                    return Err(CommandError::new("categorie_invalide", "Cette catégorie n'est pas valable."));
                }
                Some(Category { id: c.id, name: c.name.trim().to_string(), box_art_url: c.box_art_url })
            }
        };
        self.edit_active(|p| {
            p.category = category;
            Ok(())
        })?;
        self.push_profile().await;
        Ok(self.profiles_snapshot())
    }

    /// Commande `set_profile_tags { tags }` : doublons ignorés, dix tags au plus.
    pub async fn set_profile_tags(&self, tags: Vec<String>) -> Result<ProfilesDto, CommandError> {
        let tags = normalize_tags(&tags).map_err(|e: ProfileError| CommandError::new("tags_invalides", e.to_string()))?;
        self.edit_active(|p| {
            p.tags = tags;
            Ok(())
        })?;
        self.push_profile().await;
        Ok(self.profiles_snapshot())
    }

    /// Commande `send_profile` : renvoie le profil actif à Twitch (nouvel essai, reconnexion faite).
    pub async fn send_profile(&self) -> ProfilesDto {
        self.push_profile().await;
        self.profiles_snapshot()
    }

    /// Commande `search_categories { query }` : 8 catégories au plus ; une recherche vide ne part pas.
    pub async fn search_categories(&self, query: &str) -> Result<Vec<CategoryDto>, CommandError> {
        let q: String = query.trim().chars().take(100).collect();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let found = self.authed_raw(|t| t.search_categories(&q)).await.map_err(|e| match e {
            TwitchError::Unauthorized => CommandError::new("reconnexion_requise", "Reconnexion à Twitch requise pour chercher une catégorie."),
            other => twitch_error(&other),
        })?;
        Ok(found.into_iter().map(|c| CategoryDto { id: c.id, name: c.name, box_art_url: c.box_art_url }).collect())
    }

    /// Commande `get_box_art { url }` : jaquette en adresse `data:`, ou `None`.
    pub async fn box_art(&self, url: &str) -> Option<String> {
        self.box_art.get(url).await
    }

    /// Envoie le profil actif à Twitch et note l'état. Les envois se suivent un à un : le dernier gagne, puisque chacun
    /// relit le profil actif au moment de partir.
    pub(super) async fn push_profile(&self) {
        let _turn = self.push_lock.lock().await;
        let active = lock(&self.profiles).active_profile().cloned();
        let Some(profile) = active else {
            *lock(&self.profile_status) = ProfileState::Idle;
            return;
        };
        let title = profile.title.trim().to_string();
        if title.is_empty() {
            *lock(&self.profile_status) = ProfileState::Failed { kind: "title", message: "Titre requis".to_string() };
            return;
        }
        *lock(&self.profile_status) = ProfileState::Sending;
        let game = profile.category.as_ref().map(|c| c.id.clone()).unwrap_or_default();
        let tags = profile.tags.clone();
        let result = self.authed_raw(|t| t.update_channel(&title, &game, &tags)).await;
        let state = match result {
            Ok(()) => {
                let at = self.now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                ProfileState::Sent(at)
            }
            Err(e) => {
                let (kind, message) = failure(&e);
                studio_engine::diag::warn(&format!("profil : envoi à Twitch impossible ({kind})"));
                ProfileState::Failed { kind, message }
            }
        };
        *lock(&self.profile_status) = state;
    }

    /// Tâche qui envoie le profil actif quand on le lui demande (démarrage du direct) : le démarrage ne l'attend jamais.
    pub fn spawn_profile_sender(self: &Arc<Self>) -> JoinHandle<()> {
        let weak: Weak<AppCore> = Arc::downgrade(self);
        let wake = self.profile_wake.clone();
        let retry = self.settings.profile_retry_interval;
        tokio::spawn(async move {
            loop {
                // Réveil demandé (démarrage du direct, reconnexion) ou, après un échec faute de réseau, nouvel essai
                // périodique : l'envoi repart tout seul au retour de Twitch. Un refus ou un droit manquant ne boucle pas.
                let woken = tokio::select! {
                    () = wake.notified() => true,
                    () = tokio::time::sleep(retry) => false,
                };
                let Some(app) = weak.upgrade() else { break };
                if !woken && !matches!(&*lock(&app.profile_status), ProfileState::Failed { kind: "offline", .. }) {
                    continue;
                }
                app.push_profile().await;
            }
        })
    }

    /// Appel Twitch authentifié, sans jamais effacer la connexion : sur `Unauthorized`, un renouvellement du jeton puis un
    /// seul nouvel essai ; un refus persistant (jeton émis avant l'ajout de la portée `channel:manage:broadcast`) reste
    /// `Unauthorized`, et l'interface propose de se reconnecter.
    async fn authed_raw<'a, T, Fut>(&'a self, call: impl Fn(&'a dyn TwitchApi) -> Fut) -> Result<T, TwitchError>
    where
        Fut: std::future::Future<Output = Result<T, TwitchError>>,
    {
        match self.ensure_session().await {
            Ok(()) => {}
            Err(SessionError::NotLoggedIn) => return Err(TwitchError::Unauthorized),
            Err(SessionError::Failed(_)) => return Err(TwitchError::Other("réseau : session indisponible".to_string())),
        }
        let api: &'a dyn TwitchApi = &*self.twitch;
        match call(api).await {
            Err(TwitchError::Unauthorized) => {}
            other => return other,
        }
        let refreshed = match self.http.as_ref() {
            Some(http) => refresh_and_store(&*self.store, http, &self.auth_url, &self.client_id()).await,
            None => Err(AuthError::Network(String::new())),
        };
        let token = match refreshed {
            Ok(t) => t,
            Err(AuthError::StoreAfterRefresh(t)) => {
                let _ = self.store.store_token(&t);
                t
            }
            Err(AuthError::RefreshRejected | AuthError::NoStoredToken) => return Err(TwitchError::Unauthorized),
            Err(AuthError::Network(_)) => return Err(TwitchError::Other("réseau : renouvellement du jeton".to_string())),
            Err(_) => return Err(TwitchError::Other("renouvellement du jeton impossible".to_string())),
        };
        let uid = lock(&self.user_id).clone().unwrap_or_default();
        self.twitch.set_session(&token.access_token, &uid);
        call(api).await
    }
}
