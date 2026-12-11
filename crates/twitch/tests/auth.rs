use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use studio_core::config::Config;
use studio_twitch::auth::{
    poll_device_flow, refresh, start_device_flow, wait_for_token, AuthError, DeviceCode,
    refresh_and_store, MemoryStore, PollOptions, PollResult, Token, TokenStore, SCOPES,
};
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ACCESS: &str = "ACCESSSECRET-9f3a71c2";
const REFRESH: &str = "REFRESHSECRET-4b8d05e6";
const DEVICE: &str = "DEVICESECRET-77aa10cd";

fn token() -> Token {
    Token {
        access_token: ACCESS.to_string(),
        refresh_token: REFRESH.to_string(),
        expires_at: SystemTime::now() + Duration::from_secs(3600),
    }
}

fn device() -> DeviceCode {
    DeviceCode {
        user_code: "ABCDEFGH".to_string(),
        verification_uri: "https://www.twitch.tv/activate?public=true&device-code=ABCDEFGH".to_string(),
        device_code: DEVICE.to_string(),
        interval_secs: 5,
        expires_in_secs: 1800,
    }
}

fn http() -> reqwest::Client {
    reqwest::Client::new()
}

fn fast(deadline_ms: u64) -> PollOptions {
    PollOptions {
        interval: Duration::from_millis(10),
        slow_down_step: Duration::from_millis(150),
        deadline: Duration::from_millis(deadline_ms),
    }
}

fn granted_body() -> serde_json::Value {
    serde_json::json!({
        "access_token": ACCESS, "refresh_token": REFRESH, "expires_in": 14124,
        "scope": ["user:read:chat"], "token_type": "bearer"
    })
}

fn pending() -> ResponseTemplate {
    ResponseTemplate::new(400).set_body_json(serde_json::json!({"status": 400, "message": "authorization_pending"}))
}

fn error_400(message: &str) -> ResponseTemplate {
    ResponseTemplate::new(400).set_body_json(serde_json::json!({"status": 400, "message": message}))
}

// ---------- étape 1 : le jeton n'apparaît jamais dans la configuration ni dans les sorties ----------

#[test]
fn le_jeton_n_apparait_ni_dans_la_configuration_ni_dans_les_sorties() {
    let dir: PathBuf = std::env::temp_dir().join(format!("obs-leger-auth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg_path = dir.join("config.json");

    let store = MemoryStore::default();
    store.store_token(&token()).unwrap();
    let cfg = Config { client_id: "clientid-public".to_string(), channel_login: "Chaine".to_string() };
    cfg.save_to(&cfg_path).unwrap();

    let fichier = std::fs::read_to_string(&cfg_path).unwrap();
    let mut sorties = vec![
        fichier,
        format!("{cfg:?}"),
        format!("{:?}", token()),
        format!("{:?}", device()),
        format!("{:?}", fast(10)),
        format!("{:?}", PollResult::Granted(token())),
    ];
    let erreurs = [
        AuthError::Network("coupure".to_string()),
        AuthError::BadResponse("HTTP 500".to_string()),
        AuthError::Store("coffre indisponible".to_string()),
        AuthError::RefreshRejected,
        AuthError::Denied,
        AuthError::ClientRejected,
        AuthError::Expired,
    ];
    for e in &erreurs {
        sorties.push(format!("{e}"));
        sorties.push(format!("{e:?}"));
    }
    for s in &sorties {
        for secret in [ACCESS, REFRESH, DEVICE] {
            assert!(!s.contains(secret), "le secret {secret} apparait dans : {s}");
        }
    }
    // Le coffre, lui, contient bien le jeton.
    assert_eq!(store.load_token().unwrap().unwrap().access_token, ACCESS);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- jeton et coffre ----------

#[test]
fn debug_du_jeton_masque_les_secrets() {
    let s = format!("{:?}", token());
    assert!(!s.contains(ACCESS) && !s.contains(REFRESH));
    assert!(s.contains("Token"));
}

#[test]
fn coffre_memoire_aller_retour_et_effacement() {
    let store = MemoryStore::default();
    assert!(store.load_token().unwrap().is_none());
    let t = token();
    store.store_token(&t).unwrap();
    let lu = store.load_token().unwrap().unwrap();
    assert_eq!(lu.access_token, ACCESS);
    assert_eq!(lu.refresh_token, REFRESH);
    let ecart = match lu.expires_at.duration_since(t.expires_at) {
        Ok(d) => d,
        Err(e) => e.duration(),
    };
    assert!(ecart < Duration::from_secs(1), "échéance conservée à la seconde près");
    store.clear_token().unwrap();
    assert!(store.load_token().unwrap().is_none());
    store.clear_token().unwrap();
}

#[test]
fn les_portees_demandees_sont_celles_de_la_conception() {
    assert_eq!(
        SCOPES,
        [
            "user:read:chat",
            "user:write:chat",
            "moderator:manage:banned_users",
            "channel:manage:moderators",
            "channel:read:stream_key",
            "channel:manage:broadcast",
            "channel:read:subscriptions"
        ]
    );
}

// ---------- flux par code d'appareil ----------

#[tokio::test]
async fn demarrage_du_flux_envoie_client_id_et_portees_encodees() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/device"))
        .and(body_string_contains("client_id=mon-client"))
        .and(body_string_contains(
            "scopes=user%3Aread%3Achat+user%3Awrite%3Achat+moderator%3Amanage%3Abanned_users+channel%3Amanage%3Amoderators",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "device_code": DEVICE, "expires_in": 1800, "interval": 5,
            "user_code": "ABCDEFGH",
            "verification_uri": "https://www.twitch.tv/activate?public=true&device-code=ABCDEFGH"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let d = start_device_flow(&http(), &server.uri(), "mon-client").await.unwrap();
    assert_eq!(d.user_code, "ABCDEFGH");
    assert_eq!(d.device_code, DEVICE);
    assert_eq!(d.interval_secs, 5);
    assert_eq!(d.expires_in_secs, 1800);
    assert!(d.verification_uri.starts_with("https://www.twitch.tv/activate"));
}

#[tokio::test]
async fn demarrage_refuse_donne_une_erreur_sans_corps() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/device"))
        .respond_with(ResponseTemplate::new(400).set_body_string(format!("invalid client {DEVICE}")))
        .mount(&server)
        .await;
    let err = start_device_flow(&http(), &server.uri(), "x").await.unwrap_err();
    assert_eq!(err, AuthError::ClientRejected, "{err:?}");
    assert!(!format!("{err} {err:?}").contains(DEVICE));
}

#[tokio::test]
async fn demarrage_identifiant_refuse_en_401_est_distingue() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/device"))
        .respond_with(ResponseTemplate::new(401).set_body_string(format!("nope {DEVICE}")))
        .mount(&server)
        .await;
    let err = start_device_flow(&http(), &server.uri(), "x").await.unwrap_err();
    assert_eq!(err, AuthError::ClientRejected);
}

#[tokio::test]
async fn demarrage_erreur_serveur_reste_une_reponse_inattendue() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/device"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let err = start_device_flow(&http(), &server.uri(), "x").await.unwrap_err();
    assert!(matches!(err, AuthError::BadResponse(_)), "{err:?}");
}

#[tokio::test]
async fn sondage_attente_deux_fois_puis_succes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code"))
        .and(body_string_contains(format!("device_code={DEVICE}")))
        .and(body_string_contains("client_id=mon-client"))
        .respond_with(pending())
        .up_to_n_times(2)
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(granted_body()))
        .expect(1)
        .mount(&server)
        .await;

    let t = wait_for_token(&http(), &server.uri(), "mon-client", &device(), &fast(5000)).await.unwrap();
    assert_eq!(t.access_token, ACCESS);
    assert_eq!(t.refresh_token, REFRESH);
    let reste = t.expires_at.duration_since(SystemTime::now()).unwrap();
    assert!(reste > Duration::from_secs(14000) && reste <= Duration::from_secs(14124));
}

#[tokio::test]
async fn sondage_unitaire_distingue_les_quatre_etats() {
    let cas: Vec<(ResponseTemplate, PollResult)> = vec![
        (pending(), PollResult::Pending),
        (error_400("slow_down"), PollResult::SlowDown),
        (error_400("access_denied"), PollResult::Denied),
        (error_400("expired_token"), PollResult::Expired),
    ];
    for (reponse, attendu) in cas {
        let server = MockServer::start().await;
        Mock::given(method("POST")).and(path("/oauth2/token")).respond_with(reponse).mount(&server).await;
        let r = poll_device_flow(&http(), &server.uri(), "c", &device()).await.unwrap();
        assert_eq!(format!("{r:?}"), format!("{attendu:?}"));
    }
}

#[tokio::test]
async fn sondage_champ_error_standard_est_aussi_compris() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({"error": "slow_down"})))
        .mount(&server)
        .await;
    let r = poll_device_flow(&http(), &server.uri(), "c", &device()).await.unwrap();
    assert!(matches!(r, PollResult::SlowDown));
}

#[tokio::test]
async fn slow_down_augmente_l_intervalle() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .respond_with(error_400("slow_down"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(granted_body()))
        .mount(&server)
        .await;
    let debut = Instant::now();
    wait_for_token(&http(), &server.uri(), "c", &device(), &fast(5000)).await.unwrap();
    // 10 ms avant le premier essai, puis 10 + 150 ms avant le second : au moins 170 ms.
    assert!(debut.elapsed() >= Duration::from_millis(170), "{:?}", debut.elapsed());
}

#[tokio::test]
async fn acces_refuse_donne_une_erreur_typee() {
    let server = MockServer::start().await;
    Mock::given(method("POST")).and(path("/oauth2/token")).respond_with(error_400("access_denied")).mount(&server).await;
    let err = wait_for_token(&http(), &server.uri(), "c", &device(), &fast(2000)).await.unwrap_err();
    assert!(matches!(err, AuthError::Denied), "{err:?}");
}

#[tokio::test]
async fn code_expire_donne_une_erreur_typee() {
    let server = MockServer::start().await;
    Mock::given(method("POST")).and(path("/oauth2/token")).respond_with(error_400("expired_token")).mount(&server).await;
    let err = wait_for_token(&http(), &server.uri(), "c", &device(), &fast(2000)).await.unwrap_err();
    assert!(matches!(err, AuthError::Expired), "{err:?}");
}

#[tokio::test]
async fn le_sondage_s_arrete_a_l_echeance_meme_si_l_attente_dure() {
    let server = MockServer::start().await;
    Mock::given(method("POST")).and(path("/oauth2/token")).respond_with(pending()).mount(&server).await;
    let debut = Instant::now();
    let err = wait_for_token(&http(), &server.uri(), "c", &device(), &fast(120)).await.unwrap_err();
    assert!(matches!(err, AuthError::Expired), "{err:?}");
    assert!(debut.elapsed() < Duration::from_secs(2), "{:?}", debut.elapsed());
}

#[tokio::test]
async fn reponse_inattendue_pendant_le_sondage_est_une_erreur_et_non_une_boucle() {
    let server = MockServer::start().await;
    Mock::given(method("POST")).and(path("/oauth2/token")).respond_with(ResponseTemplate::new(500).set_body_string(format!("erreur {DEVICE} {REFRESH} {ACCESS}"))).expect(1).mount(&server).await;
    let err = wait_for_token(&http(), &server.uri(), "c", &device(), &fast(2000)).await.unwrap_err();
    assert!(matches!(err, AuthError::BadResponse(_)), "{err:?}");
    let txt = format!("{err} {err:?}");
    assert!(!txt.contains(DEVICE) && !txt.contains(REFRESH) && !txt.contains(ACCESS), "{txt}");
}

#[tokio::test]
async fn reseau_indisponible_donne_une_erreur_reseau() {
    // Port local fermé : la connexion est refusée immédiatement.
    let err = start_device_flow(&http(), "http://127.0.0.1:1", "c").await.unwrap_err();
    assert!(matches!(err, AuthError::Network(_)), "{err:?}");
}

// ---------- renouvellement ----------

#[tokio::test]
async fn renouvellement_reussi_donne_un_nouveau_jeton_complet() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("grant_type=refresh_token"))
        .and(body_string_contains(format!("refresh_token={REFRESH}")))
        .and(body_string_contains("client_id=mon-client"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "access_token": "NOUVEAUACCES", "refresh_token": "NOUVEAURENOUV", "expires_in": 14000,
            "scope": ["user:read:chat"], "token_type": "bearer"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let t = refresh(&http(), &server.uri(), "mon-client", REFRESH).await.unwrap();
    assert_eq!(t.access_token, "NOUVEAUACCES");
    assert_eq!(t.refresh_token, "NOUVEAURENOUV");
    assert!(t.expires_at > SystemTime::now() + Duration::from_secs(13000));
}

#[tokio::test]
async fn renouvellement_refuse_demande_une_reconnexion() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .respond_with(ResponseTemplate::new(400).set_body_json(
            serde_json::json!({"status": 400, "message": format!("Invalid refresh token {REFRESH} {ACCESS}")}),
        ))
        .mount(&server)
        .await;
    let err = refresh(&http(), &server.uri(), "c", REFRESH).await.unwrap_err();
    assert!(matches!(err, AuthError::RefreshRejected), "{err:?}");
    assert!(!format!("{err} {err:?}").contains(REFRESH));
}

// ---------- renouvellement avec enregistrement ----------

/// Coffre dont l'écriture échoue quand `fail_store` est vrai.
struct FlakyStore {
    inner: MemoryStore,
    fail_store: Mutex<bool>,
}

impl TokenStore for FlakyStore {
    fn store_token(&self, t: &Token) -> Result<(), AuthError> {
        if *self.fail_store.lock().unwrap() {
            return Err(AuthError::Store("coffre verrouillé".to_string()));
        }
        self.inner.store_token(t)
    }
    fn load_token(&self) -> Result<Option<Token>, AuthError> {
        self.inner.load_token()
    }
    fn clear_token(&self) -> Result<(), AuthError> {
        self.inner.clear_token()
    }
}

async fn serveur_renouvellement() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains(format!("refresh_token={REFRESH}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "access_token": "NOUVEAUACCES", "refresh_token": "NOUVEAURENOUV", "expires_in": 14000,
            "token_type": "bearer"
        })))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn renouvellement_enregistre_remplace_le_jeton() {
    let server = serveur_renouvellement().await;
    let store = FlakyStore { inner: MemoryStore::default(), fail_store: Mutex::new(false) };
    store.store_token(&token()).unwrap();
    let t = refresh_and_store(&store, &http(), &server.uri(), "c").await.unwrap();
    assert_eq!(t.refresh_token, "NOUVEAURENOUV");
    assert_eq!(store.load_token().unwrap().unwrap().refresh_token, "NOUVEAURENOUV");
}

#[tokio::test]
async fn echec_d_enregistrement_apres_renouvellement_rend_le_jeton_recuperable() {
    let server = serveur_renouvellement().await;
    let store = FlakyStore { inner: MemoryStore::default(), fail_store: Mutex::new(false) };
    store.store_token(&token()).unwrap();
    *store.fail_store.lock().unwrap() = true;
    let err = refresh_and_store(&store, &http(), &server.uri(), "c").await.unwrap_err();
    let texte = format!("{err} {err:?}");
    assert!(!texte.contains("NOUVEAUACCES") && !texte.contains("NOUVEAURENOUV"), "{texte}");
    match err {
        AuthError::StoreAfterRefresh(t) => {
            *store.fail_store.lock().unwrap() = false;
            store.store_token(&t).unwrap();
            assert_eq!(store.load_token().unwrap().unwrap().refresh_token, "NOUVEAURENOUV");
        }
        autre => panic!("erreur inattendue : {autre:?}"),
    }
}

#[tokio::test]
async fn renouvellement_sans_jeton_enregistre_est_une_erreur_claire() {
    let server = MockServer::start().await;
    let store = MemoryStore::default();
    let err = refresh_and_store(&store, &http(), &server.uri(), "c").await.unwrap_err();
    assert!(matches!(err, AuthError::NoStoredToken), "{err:?}");
    assert!(err.to_string().contains("Aucun jeton"));
}

#[tokio::test]
async fn renouvellement_refuse_laisse_l_ancien_jeton() {
    let server = MockServer::start().await;
    Mock::given(method("POST")).and(path("/oauth2/token")).respond_with(error_400("Invalid refresh token")).mount(&server).await;
    let store = MemoryStore::default();
    store.store_token(&token()).unwrap();
    let err = refresh_and_store(&store, &http(), &server.uri(), "c").await.unwrap_err();
    assert!(matches!(err, AuthError::RefreshRejected), "{err:?}");
    assert_eq!(store.load_token().unwrap().unwrap().refresh_token, REFRESH);
}

#[tokio::test]
async fn deux_renouvellements_simultanes_sont_serialises() {
    let server = MockServer::start().await;
    // Le premier échange réussit ; le jeton de renouvellement d'origine devient invalide ensuite.
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains(format!("refresh_token={REFRESH}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "access_token": "A2", "refresh_token": "R2", "expires_in": 14000, "token_type": "bearer"
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .and(body_string_contains("refresh_token=R2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "access_token": "A3", "refresh_token": "R3", "expires_in": 14000, "token_type": "bearer"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST")).and(path("/oauth2/token")).respond_with(error_400("Invalid refresh token")).mount(&server).await;
    let store = MemoryStore::default();
    store.store_token(&token()).unwrap();
    let h = http();
    let uri = server.uri();
    let (a, b) = tokio::join!(
        refresh_and_store(&store, &h, &uri, "c"),
        refresh_and_store(&store, &h, &uri, "c")
    );
    assert!(a.is_ok() && b.is_ok(), "{a:?} {b:?}");
    assert_eq!(store.load_token().unwrap().unwrap().refresh_token, "R3");
}

// ---------- débordements ----------

#[test]
fn entree_du_coffre_corrompue_avec_echeance_enorme_ne_panique_pas() {
    // Chemin `decode` : on place l'entrée corrompue via un coffre qui renvoie du JSON brut.
    struct Brut;
    impl TokenStore for Brut {
        fn store_token(&self, _: &Token) -> Result<(), AuthError> {
            Ok(())
        }
        fn load_token(&self) -> Result<Option<Token>, AuthError> {
            studio_twitch::auth::decode_stored(
                r#"{"access_token":"a","refresh_token":"r","expires_at_unix":18446744073709551615}"#,
            )
            .map(Some)
        }
        fn clear_token(&self) -> Result<(), AuthError> {
            Ok(())
        }
    }
    let err = Brut.load_token().unwrap_err();
    assert_eq!(err, AuthError::Store("jeton illisible dans le coffre".to_string()));
}

#[tokio::test]
async fn expires_in_enorme_donne_une_erreur_et_non_une_panique() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .respond_with(ResponseTemplate::new(200).set_body_string(format!(
            r#"{{"access_token":"{ACCESS}","refresh_token":"{REFRESH}","expires_in":18446744073709551615}}"#
        )))
        .mount(&server)
        .await;
    let err = refresh(&http(), &server.uri(), "c", "x").await.unwrap_err();
    assert!(matches!(err, AuthError::BadResponse(_)), "{err:?}");
    let err = poll_device_flow(&http(), &server.uri(), "c", &device()).await.unwrap_err();
    assert!(matches!(err, AuthError::BadResponse(_)), "{err:?}");
    let txt = format!("{err} {err:?}");
    assert!(!txt.contains(ACCESS) && !txt.contains(REFRESH));
}

#[tokio::test]
async fn intervalle_nul_est_releve_a_une_milliseconde() {
    let server = MockServer::start().await;
    Mock::given(method("POST")).and(path("/oauth2/token")).respond_with(pending()).mount(&server).await;
    let opts = PollOptions { interval: Duration::ZERO, slow_down_step: Duration::ZERO, deadline: Duration::from_millis(60) };
    let err = wait_for_token(&http(), &server.uri(), "c", &device(), &opts).await.unwrap_err();
    assert!(matches!(err, AuthError::Expired), "{err:?}");
    let n = server.received_requests().await.unwrap().len();
    assert!(n <= 61, "au plus un sondage par milliseconde, reçu {n}");
}

#[test]
fn le_coffre_systeme_est_indisponible_hors_windows() {
    if !cfg!(windows) {
        let err = studio_twitch::auth::load_token().unwrap_err();
        assert_eq!(err, AuthError::Store("coffre système indisponible sur cette plateforme".to_string()));
    }
}
