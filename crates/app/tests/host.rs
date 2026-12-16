//! Tests de `AppHost` : premier lancement, validation de la configuration, avertissements et
//! démarrages qui suivent la connexion. Tout contre des faux, jamais de réseau externe.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use serde_json::json;
use studio_app::dto::LoginState;
use studio_app::{
    production_core, AppCore, AppDeps, AppHost, ChatBackend, Clock, CommandError, CoreFactory,
};
use studio_core::config::Config;
use studio_engine::FakeEngine;
use studio_twitch::auth::{MemoryStore, Token, TokenStore};
use studio_twitch::{ChatStream, StreamKey, TwitchApi, TwitchError, TwitchUser};
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct FakeTwitch;

#[async_trait]
impl TwitchApi for FakeTwitch {
    async fn ban_user(&self, _: &str, _: &str) -> Result<(), TwitchError> {
        Ok(())
    }
    async fn add_moderator(&self, _: &str) -> Result<(), TwitchError> {
        Ok(())
    }
    async fn send_message(&self, _: &str) -> Result<(), TwitchError> {
        Ok(())
    }
    async fn get_stream_key(&self) -> Result<StreamKey, TwitchError> {
        Ok(StreamKey::new("live_1_KEY".to_string()))
    }
    async fn get_viewer_count(&self) -> Result<Option<u32>, TwitchError> {
        Ok(None)
    }
    async fn get_user(&self) -> Result<TwitchUser, TwitchError> {
        Ok(TwitchUser { id: "777".into(), login: "moncanal".into() })
    }
    fn set_session(&self, _: &str, _: &str) {}
}

struct FakeChat;

#[async_trait]
impl ChatBackend for FakeChat {
    async fn badge_catalog(&self) -> Result<HashMap<String, String>, TwitchError> {
        Ok(HashMap::new())
    }
    fn open_stream(&self) -> ChatStream {
        struct NoSub;
        #[async_trait]
        impl studio_twitch::ChatSubscriber for NoSub {
            async fn subscribe_chat(&self, _: &str) -> Result<(), TwitchError> {
                Ok(())
            }
        }
        ChatStream::connect("ws://127.0.0.1:1/".into(), Arc::new(NoSub))
    }
}

static DIRS: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let n = DIRS.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("obs-leger-host-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Rig {
    host: Arc<AppHost>,
    dir: PathBuf,
    builds: Arc<Mutex<Vec<Config>>>,
    store: Arc<MemoryStore>,
    clock: Arc<Mutex<SystemTime>>,
}

struct Opts {
    config_file: Option<String>,
    fail_factory: bool,
    logged_in: bool,
    auth_url: String,
    scenes_file: Option<String>,
    notice: Option<String>,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            config_file: None,
            fail_factory: false,
            logged_in: false,
            auth_url: "http://127.0.0.1:1".into(),
            scenes_file: None,
            notice: None,
        }
    }
}

fn rig(o: Opts) -> Rig {
    let dir = temp_dir();
    if let Some(c) = &o.config_file {
        std::fs::write(dir.join("config.json"), c).unwrap();
    }
    if let Some(s) = &o.scenes_file {
        std::fs::write(dir.join("scenes.json"), s).unwrap();
    }
    let builds: Arc<Mutex<Vec<Config>>> = Arc::new(Mutex::new(vec![]));
    let store = Arc::new(MemoryStore::default());
    // Proche de l'heure réelle : le coeur date les jetons reçus avec l'horloge système.
    let clock = Arc::new(Mutex::new(SystemTime::now()));
    if o.logged_in {
        store
            .store_token(&Token {
                access_token: "ACCESS".into(),
                refresh_token: "REFRESH".into(),
                expires_at: *clock.lock().unwrap() + Duration::from_secs(3 * 3600),
            })
            .unwrap();
    }
    let factory: CoreFactory = {
        let builds = builds.clone();
        let store = store.clone();
        let clock = clock.clone();
        let dir = dir.clone();
        let fail = o.fail_factory;
        let auth_url = o.auth_url.clone();
        Box::new(move |config: Config| {
            builds.lock().unwrap().push(config.clone());
            if fail {
                return Err(CommandError::new("moteur", "Le moteur de diffusion n'a pas démarré."));
            }
            let mut deps = AppDeps::new(
                Box::new(FakeEngine::new()),
                Arc::new(FakeTwitch),
                Arc::new(FakeChat),
                store.clone(),
                config,
                dir.join("scenes.json"),
            );
            deps.auth_url = auth_url.clone();
            let c = clock.clone();
            let clk: Clock = Arc::new(move || *c.lock().unwrap());
            deps.clock = clk;
            deps.settings.chat_host = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
            deps.settings.chat_port = 0;
            Ok(AppCore::new(deps))
        })
    };
    let host = Arc::new(AppHost::new(dir.join("config.json"), factory, o.notice));
    Rig { host, dir, builds, store, clock }
}

const GOOD: &str = r#"{"client_id":"abc123XYZ","channel_login":"moncanal"}"#;

// ---------------------------------------------------------------------------------------------
// Premier lancement et configuration

#[tokio::test]
async fn premier_lancement_sans_configuration_ni_coeur() {
    let r = rig(Opts::default());
    let c = r.host.get_config();
    assert!(!c.configured);
    assert_eq!((c.client_id.as_str(), c.channel_login.as_str()), ("", ""));
    assert_eq!(c.warning, None);
    assert_eq!(r.host.core().err().unwrap().code, "configuration");
    assert_eq!(r.host.get_status().await.unwrap_err().code, "configuration");
    assert_eq!(r.host.chat_pairing().await.unwrap_err().code, "configuration");
    assert!(r.builds.lock().unwrap().is_empty());
}

#[tokio::test]
async fn la_configuration_saisie_est_normalisee_enregistree_et_construit_le_coeur() {
    let r = rig(Opts::default());
    r.host.set_config("  abc123XYZ ".into(), " @MonCanal ".into()).await.unwrap();
    let c = r.host.get_config();
    assert!(c.configured);
    assert_eq!((c.client_id.as_str(), c.channel_login.as_str()), ("abc123XYZ", "moncanal"));
    let saved = Config::load_from(&r.dir.join("config.json")).unwrap().unwrap();
    assert_eq!(saved, Config { client_id: "abc123XYZ".into(), channel_login: "moncanal".into() });
    assert_eq!(r.builds.lock().unwrap().clone(), vec![saved]);
    assert!(!r.host.core().unwrap().list_scenes().is_empty());
    assert!(!r.host.get_status().await.unwrap().logged_in);
}

#[tokio::test]
async fn la_configuration_refusee_ne_construit_rien_et_n_ecrit_rien() {
    let r = rig(Opts::default());
    let too_long = "a".repeat(101);
    let long_login = "a".repeat(26);
    let cases: Vec<(&str, &str)> = vec![
        ("", "moncanal"),
        ("   ", "moncanal"),
        ("abc def", "moncanal"),
        ("abc\u{e9}", "moncanal"),
        ("abc\"}", "moncanal"),
        (too_long.as_str(), "moncanal"),
        ("abc123", ""),
        ("abc123", "   "),
        ("abc123", "mon canal"),
        ("abc123", "mon-canal"),
        ("abc123", "../x"),
        ("abc123", long_login.as_str()),
    ];
    for (id, login) in cases {
        let err = r.host.set_config(id.into(), login.into()).await.unwrap_err();
        assert_eq!(err.code, "configuration_invalide", "{id:?} {login:?}");
        assert!(!err.message.is_empty());
    }
    assert!(r.builds.lock().unwrap().is_empty());
    assert!(!r.dir.join("config.json").exists());
    assert!(!r.host.get_config().configured);
}

#[tokio::test]
async fn une_seconde_saisie_est_refusee_sans_reconstruire() {
    let r = rig(Opts::default());
    r.host.set_config("abc123".into(), "moncanal".into()).await.unwrap();
    let err = r.host.set_config("autre".into(), "autrecanal".into()).await.unwrap_err();
    assert_eq!(err.code, "deja_configure");
    // Le message dit où est le fichier et comment revoir le formulaire.
    let path = r.dir.join("config.json").display().to_string();
    assert!(err.message.contains(&path), "{}", err.message);
    assert!(err.message.contains("supprimez ce fichier"), "{}", err.message);
    assert!(err.message.contains("formulaire du premier lancement"), "{}", err.message);
    assert_eq!(r.builds.lock().unwrap().len(), 1);
    assert_eq!(r.host.get_config().client_id, "abc123");
    assert_eq!(Config::load_from(&r.dir.join("config.json")).unwrap().unwrap().client_id, "abc123");
}

#[tokio::test]
async fn deux_saisies_simultanees_ne_construisent_le_coeur_qu_une_fois() {
    let r = rig(Opts::default());
    let (a, b) = tokio::join!(
        r.host.set_config("abc123".into(), "moncanal".into()),
        r.host.set_config("def456".into(), "moncanal".into()),
    );
    assert_eq!([a.is_ok(), b.is_ok()].iter().filter(|x| **x).count(), 1);
    assert_eq!(r.builds.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn un_moteur_qui_ne_demarre_pas_a_la_saisie_n_enregistre_rien() {
    let r = rig(Opts { fail_factory: true, ..Opts::default() });
    let err = r.host.set_config("abc123".into(), "moncanal".into()).await.unwrap_err();
    assert_eq!(err.code, "moteur");
    assert!(!r.dir.join("config.json").exists());
    assert!(!r.host.get_config().configured, "la saisie peut être refaite");
}

#[tokio::test]
async fn une_configuration_existante_construit_le_coeur_au_lancement() {
    let r = rig(Opts { config_file: Some(GOOD.into()), ..Opts::default() });
    let c = r.host.get_config();
    assert!(c.configured);
    assert_eq!(c.client_id, "abc123XYZ");
    assert!(r.host.core().is_ok());
    assert_eq!(r.builds.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn un_fichier_incomplet_prerempli_le_formulaire_sans_construire() {
    let r = rig(Opts {
        config_file: Some(r#"{"client_id":"abc123","channel_login":""}"#.into()),
        ..Opts::default()
    });
    let c = r.host.get_config();
    assert!(!c.configured);
    assert_eq!(c.client_id, "abc123");
    assert!(r.builds.lock().unwrap().is_empty());
    r.host.set_config("abc123".into(), "moncanal".into()).await.unwrap();
    assert!(r.host.get_config().configured);
}

#[tokio::test]
async fn un_fichier_illisible_demande_une_nouvelle_saisie_avec_un_avertissement() {
    let r = rig(Opts { config_file: Some("{ pas du json".into()), ..Opts::default() });
    let c = r.host.get_config();
    assert!(!c.configured);
    let w = c.warning.expect("avertissement");
    assert!(w.contains("illisible"), "{w}");
    assert!(!w.contains("pas du json"), "le contenu du fichier n'est pas recopié");
    r.host.set_config("abc123".into(), "moncanal".into()).await.unwrap();
    let c = r.host.get_config();
    assert!(c.configured);
    assert_eq!(c.warning, None);
}

#[tokio::test]
async fn un_moteur_qui_ne_demarre_pas_au_lancement_est_signale_par_chaque_commande() {
    let r = rig(Opts { config_file: Some(GOOD.into()), fail_factory: true, ..Opts::default() });
    assert!(r.host.get_config().configured, "la configuration est là : pas de formulaire");
    assert_eq!(r.host.core().err().unwrap().code, "moteur");
    assert_eq!(r.host.get_status().await.unwrap_err().code, "moteur");
    assert_eq!(
        r.host.set_config("abc123".into(), "moncanal".into()).await.unwrap_err().code,
        "deja_configure"
    );
}

#[test]
fn le_json_de_la_configuration_est_en_camel_case() {
    let c = studio_app::ConfigDto {
        client_id: "a".into(),
        channel_login: "b".into(),
        configured: true,
        warning: None,
    };
    assert_eq!(serde_json::to_value(&c).unwrap(), json!({"clientId":"a","channelLogin":"b","configured":true}));
}

// ---------------------------------------------------------------------------------------------
// Avertissements et démarrages

#[tokio::test]
async fn la_version_de_developpement_ajoute_son_avertissement_au_statut() {
    let r = rig(Opts {
        config_file: Some(GOOD.into()),
        notice: Some("Moteur simulé.".into()),
        ..Opts::default()
    });
    assert_eq!(r.host.get_status().await.unwrap().warning.as_deref(), Some("Moteur simulé."));
}

#[tokio::test]
async fn l_avertissement_des_scenes_et_celui_du_developpement_se_cumulent() {
    let r = rig(Opts {
        config_file: Some(GOOD.into()),
        scenes_file: Some("{ illisible".into()),
        notice: Some("Moteur simulé.".into()),
        ..Opts::default()
    });
    let w = r.host.get_status().await.unwrap().warning.unwrap();
    assert!(w.starts_with("Moteur simulé. "), "{w}");
    assert!(w.contains("illisible"), "{w}");
}

#[tokio::test]
async fn sans_avertissement_le_champ_est_absent_du_json() {
    let r = rig(Opts { config_file: Some(GOOD.into()), ..Opts::default() });
    let st = r.host.get_status().await.unwrap();
    assert_eq!(st.warning, None);
    assert!(serde_json::to_value(&st).unwrap().get("warning").is_none());
}

#[tokio::test]
async fn le_jumelage_du_tchat_demarre_le_tchat_et_reste_stable() {
    let r = rig(Opts { config_file: Some(GOOD.into()), logged_in: true, ..Opts::default() });
    let a = r.host.chat_pairing().await.unwrap();
    assert!(a.url.starts_with("http://127.0.0.1:"), "{}", a.url);
    assert!(a.qr_svg.contains("<svg"));
    let b = r.host.chat_pairing().await.unwrap();
    assert_eq!(a, b, "même adresse et même jeton tant que le tchat tourne");
}

#[tokio::test]
async fn le_jumelage_sans_connexion_donne_non_connecte() {
    let r = rig(Opts { config_file: Some(GOOD.into()), ..Opts::default() });
    assert_eq!(r.host.chat_pairing().await.unwrap_err().code, "non_connecte");
}

#[tokio::test]
async fn activer_demarre_le_tchat_si_connecte_et_une_seule_fois() {
    let r = rig(Opts { config_file: Some(GOOD.into()), logged_in: true, ..Opts::default() });
    assert_eq!(r.host.core().unwrap().chat_pairing().unwrap_err().code, "tchat_inactif");
    r.host.activate().await;
    let first = r.host.core().unwrap().chat_pairing().expect("tchat démarré");
    r.host.activate().await;
    assert_eq!(r.host.core().unwrap().chat_pairing().unwrap(), first);
}

#[tokio::test]
async fn activer_sans_connexion_ne_demarre_pas_le_tchat() {
    let r = rig(Opts { config_file: Some(GOOD.into()), ..Opts::default() });
    r.host.activate().await;
    assert_eq!(r.host.core().unwrap().chat_pairing().unwrap_err().code, "tchat_inactif");
}

#[tokio::test]
async fn activer_sans_coeur_ne_fait_rien() {
    let r = rig(Opts::default());
    r.host.activate().await;
    assert!(r.host.core().is_err());
}

#[tokio::test]
async fn la_saisie_du_premier_lancement_active_le_tchat_si_deja_connecte() {
    let r = rig(Opts { logged_in: true, ..Opts::default() });
    r.host.set_config("abc123".into(), "moncanal".into()).await.unwrap();
    assert!(r.host.core().unwrap().chat_pairing().is_ok());
}

#[tokio::test]
async fn la_connexion_reussie_demarre_le_tchat_en_arriere_plan() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/device"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "device_code": "DEVICESECRET", "user_code": "ABCD-EFGH",
            "verification_uri": "https://www.twitch.tv/activate", "interval": 5, "expires_in": 600
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("device_code=DEVICESECRET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "GRANTED", "refresh_token": "GRANTEDREFRESH", "expires_in": 14400
        })))
        .mount(&server)
        .await;
    let r = rig(Opts { config_file: Some(GOOD.into()), auth_url: server.uri(), ..Opts::default() });
    let core = r.host.core().unwrap();
    core.login_start().await.unwrap();
    *r.clock.lock().unwrap() += Duration::from_secs(6);
    assert_eq!(r.host.login_poll().await.unwrap().state, LoginState::Done);
    assert_eq!(r.store.load_token().unwrap().unwrap().access_token, "GRANTED");
    tokio::time::timeout(Duration::from_secs(5), async {
        while core.chat_pairing().is_err() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("tchat démarré après la connexion");
}

#[tokio::test]
async fn une_interrogation_en_attente_ne_demarre_pas_le_tchat() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/device"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "device_code": "DEVICESECRET", "user_code": "ABCD-EFGH",
            "verification_uri": "https://www.twitch.tv/activate", "interval": 5, "expires_in": 600
        })))
        .mount(&server)
        .await;
    let r = rig(Opts { config_file: Some(GOOD.into()), auth_url: server.uri(), ..Opts::default() });
    r.host.core().unwrap().login_start().await.unwrap();
    assert_eq!(r.host.login_poll().await.unwrap().state, LoginState::Pending);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(r.host.core().unwrap().chat_pairing().unwrap_err().code, "tchat_inactif");
}

// ---------------------------------------------------------------------------------------------
// Assemblage de production

#[test]
fn l_assemblage_de_production_se_construit_sans_reseau() {
    let core = production_core(
        Config { client_id: "abc123".into(), channel_login: "moncanal".into() },
        Box::new(FakeEngine::new()),
    );
    assert!(core.is_ok());
}

#[tokio::test]
async fn is_streaming_est_faux_sans_configuration_et_au_repos() {
    let r = rig(Opts::default());
    assert!(!r.host.is_streaming(), "rien n'est configuré");
    r.host.set_config("abc123".into(), "moncanal".into()).await.unwrap();
    assert!(!r.host.is_streaming(), "configuré mais au repos");
}

#[tokio::test]
async fn activate_met_la_scene_initiale_a_l_antenne() {
    let r = rig(Opts { config_file: Some(GOOD.into()), ..Opts::default() });
    assert_eq!(r.host.get_status().await.unwrap().current_scene, None);
    r.host.activate().await;
    assert_eq!(r.host.get_status().await.unwrap().current_scene.as_deref(), Some("Démarrage"));
}

// ---------------------------------------------------------------------------------------------
// Modification de la configuration depuis le menu Twitch

#[tokio::test]
async fn changer_seulement_la_chaine_garde_la_connexion_et_le_coeur() {
    let r = rig(Opts { config_file: Some(GOOD.into()), logged_in: true, ..Opts::default() });
    let logged_out = r.host.update_config(" abc123XYZ ".into(), "@AutreCanal".into()).await.unwrap();
    assert!(!logged_out);
    assert!(r.store.load_token().unwrap().is_some(), "le jeton reste");
    assert_eq!(r.builds.lock().unwrap().len(), 1, "le coeur (et le moteur) n'est pas reconstruit");
    let c = r.host.get_config();
    assert_eq!((c.client_id.as_str(), c.channel_login.as_str()), ("abc123XYZ", "autrecanal"));
    let on_disk = std::fs::read_to_string(r.dir.join("config.json")).unwrap();
    assert!(on_disk.contains("autrecanal"), "{on_disk}");
}

#[tokio::test]
async fn changer_d_identifiant_efface_le_jeton_et_deconnecte() {
    let r = rig(Opts { config_file: Some(GOOD.into()), logged_in: true, ..Opts::default() });
    assert!(r.host.get_status().await.unwrap().logged_in);
    let logged_out = r.host.update_config("nouveau789".into(), "moncanal".into()).await.unwrap();
    assert!(logged_out);
    assert!(r.store.load_token().unwrap().is_none(), "jeton effacé");
    assert!(!r.host.get_status().await.unwrap().logged_in);
    assert_eq!(r.host.get_config().client_id, "nouveau789");
    assert!(std::fs::read_to_string(r.dir.join("config.json")).unwrap().contains("nouveau789"));
    assert_eq!(r.builds.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn la_modification_est_validee_et_refusee_sans_configuration() {
    let r = rig(Opts::default());
    assert_eq!(r.host.update_config("abc123".into(), "moncanal".into()).await.unwrap_err().code, "configuration");
    let r = rig(Opts { config_file: Some(GOOD.into()), logged_in: true, ..Opts::default() });
    assert_eq!(r.host.update_config("a b".into(), "moncanal".into()).await.unwrap_err().code, "configuration_invalide");
    assert_eq!(r.host.update_config("abc".into(), "".into()).await.unwrap_err().code, "configuration_invalide");
    assert!(r.store.load_token().unwrap().is_some());
    assert_eq!(r.host.get_config().client_id, "abc123XYZ");
}

#[tokio::test]
async fn la_modification_est_refusee_pendant_un_direct() {
    let r = rig(Opts { config_file: Some(GOOD.into()), logged_in: true, ..Opts::default() });
    r.host.core().unwrap().start_stream().await.unwrap();
    assert!(r.host.is_streaming());
    let err = r.host.update_config("nouveau789".into(), "moncanal".into()).await.unwrap_err();
    assert_eq!(err.code, "en_direct");
    assert!(r.store.load_token().unwrap().is_some(), "rien n'a changé");
    assert_eq!(r.host.get_config().client_id, "abc123XYZ");
}

// ---------------------------------------------------------------------------------------------
// Adresses de scènes reçues (touche du Stream Deck)

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[tokio::test]
async fn une_adresse_de_scene_recue_devient_une_demande_de_scene_rendue_une_fois() {
    let r = rig(Opts { config_file: Some(GOOD.into()), ..Opts::default() });
    assert!(r.host.scene_url_received(&args(&["obs-leger.exe", "streamlight://scene/pause"])));
    assert_eq!(r.host.take_scene_request().as_deref(), Some("Pause"));
    assert_eq!(r.host.take_scene_request(), None, "la demande est consommée");
}

#[tokio::test]
async fn une_scene_inconnue_ou_une_adresse_mal_formee_ne_demande_rien() {
    let r = rig(Opts { config_file: Some(GOOD.into()), ..Opts::default() });
    assert!(r.host.scene_url_received(&args(&["x.exe", "streamlight://scene/n-existe-pas"])));
    assert_eq!(r.host.take_scene_request(), None, "scène inconnue : rien d'autre qu'une ligne au journal");
    for bad in ["streamlight://scene/", "streamlight://autre/jeu", "streamlight://scene/Jeu", "streamlight://scene/a/b"] {
        assert!(!r.host.scene_url_received(&args(&["x.exe", bad])), "{bad}");
        assert_eq!(r.host.take_scene_request(), None, "{bad}");
    }
}

#[tokio::test]
async fn le_relancement_de_l_installateur_n_est_pas_une_demande_de_scene() {
    let r = rig(Opts { config_file: Some(GOOD.into()), ..Opts::default() });
    assert!(!r.host.scene_url_received(&args(&["C:\\Program Files\\StreamLight\\obs-leger.exe"])));
    assert_eq!(r.host.take_scene_request(), None);
}

#[tokio::test]
async fn une_demande_arrivee_avant_la_configuration_attend_le_coeur() {
    let r = rig(Opts::default());
    assert!(r.host.scene_url_received(&args(&["x.exe", "streamlight://scene/fin"])));
    assert_eq!(r.host.take_scene_request(), None, "pas de coeur : la demande reste en attente");
    r.host.set_config("abc123XYZ".into(), "moncanal".into()).await.unwrap();
    assert_eq!(r.host.take_scene_request().as_deref(), Some("Fin"));
}

// ---------------------------------------------------------------------------------------------
// Adresse du tchat reçue (touche du Stream Deck du tchat)

#[tokio::test]
async fn l_adresse_du_tchat_est_reconnue_sans_etre_une_demande_de_scene() {
    let r = rig(Opts { config_file: Some(GOOD.into()), ..Opts::default() });
    let a = args(&["obs-leger.exe", "streamlight://tchat"]);
    assert!(r.host.chat_url_received(&a));
    assert!(!r.host.scene_url_received(&a), "ce n'est pas une scène");
    assert_eq!(r.host.take_scene_request(), None);
    assert!(!r.host.chat_url_received(&args(&["x.exe", "streamlight://scene/pause"])));
    assert!(!r.host.chat_url_received(&args(&["x.exe", "streamlight://tchat/x"])));
    assert!(!r.host.chat_url_received(&args(&["C:\\Program Files\\StreamLight\\obs-leger.exe"])));
    // Une adresse de scène continue de marcher.
    assert!(r.host.scene_url_received(&args(&["x.exe", "streamlight://scene/pause"])));
    assert_eq!(r.host.take_scene_request().as_deref(), Some("Pause"));
}
