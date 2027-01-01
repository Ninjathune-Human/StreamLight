//! Choix Qualité, Performance P4 ou Performance P3 (spec 2026-12-24) : enregistré dans `sortie.json` avec le format, refusé pendant un
//! direct, donné au moteur au démarrage. Et choix de l'écran capté, dans le même fichier. Moteur simulé, ni Tauri ni Windows.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use studio_app::{AppCore, AppDeps, ChatBackend};
use studio_core::config::Config;
use studio_engine::{Encoding, FakeEngine};
use studio_twitch::auth::{MemoryStore, Token, TokenStore};
use studio_twitch::{ChatStream, StreamKey, TwitchApi, TwitchError, TwitchUser};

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
    let d = std::env::temp_dir().join(format!("obs-leger-app-encodage-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Cœur connecté sur `dir`, et l'encodage avec lequel le moteur a démarré son dernier direct.
fn core_in(dir: &Path) -> (Arc<AppCore>, Arc<Mutex<Option<Encoding>>>) {
    let engine = FakeEngine::new();
    let started = engine.started_encoding_handle();
    (core_avec(dir, engine), started)
}

fn core_avec(dir: &Path, engine: FakeEngine) -> Arc<AppCore> {
    let store = Arc::new(MemoryStore::default());
    store
        .store_token(&Token {
            access_token: "acces".into(),
            refresh_token: "renouvellement".into(),
            expires_at: SystemTime::now() + Duration::from_secs(3 * 3600),
        })
        .unwrap();
    let mut deps = AppDeps::new(
        Box::new(engine),
        Arc::new(FakeTwitch),
        Arc::new(FakeChat),
        store,
        Config { client_id: "cid".into(), channel_login: "moncanal".into() },
        dir.join("scenes.json"),
    );
    deps.settings.chat_host = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
    deps.settings.chat_port = 0;
    Arc::new(AppCore::new(deps))
}

fn sortie(dir: &Path) -> Option<serde_json::Value> {
    std::fs::read_to_string(dir.join("sortie.json")).ok().map(|t| serde_json::from_str(&t).unwrap())
}

#[tokio::test]
async fn l_encodage_est_qualite_au_depart_et_chaque_choix_est_relu_au_lancement_suivant() {
    let dir = temp_dir();
    let (app, _) = core_in(&dir);
    assert_eq!(app.encoding(), Encoding::Quality);
    assert_eq!(sortie(&dir), None);
    drop(app);
    for (id, attendu) in [("p4", Encoding::P4), ("p3", Encoding::P3)] {
        let (app, _) = core_in(&dir);
        app.set_encoding(id).unwrap();
        assert_eq!(app.encoding(), attendu);
        assert_eq!(sortie(&dir), Some(serde_json::json!({ "encodage": id })));
        drop(app);
        let (app, _) = core_in(&dir);
        assert_eq!(app.encoding(), attendu);
    }
    let (app, _) = core_in(&dir);
    app.set_encoding("qualite").unwrap();
    assert_eq!(sortie(&dir), None);
}

#[tokio::test]
async fn sortie_json_porte_les_deux_reglages_et_ne_disparait_que_s_ils_sont_au_defaut() {
    let dir = temp_dir();
    let (app, _) = core_in(&dir);
    app.set_output_format("21:9").unwrap();
    app.set_encoding("p4").unwrap();
    assert_eq!(sortie(&dir), Some(serde_json::json!({ "format": "21:9", "encodage": "p4" })));
    app.set_output_format("16:9").unwrap();
    assert_eq!(sortie(&dir), Some(serde_json::json!({ "encodage": "p4" })));
    app.set_output_format("4:3").unwrap();
    app.set_encoding("qualite").unwrap();
    assert_eq!(sortie(&dir), Some(serde_json::json!({ "format": "4:3" })));
    app.set_output_format("16:9").unwrap();
    assert_eq!(sortie(&dir), None);
}

#[tokio::test]
async fn un_fichier_illisible_ou_une_valeur_inconnue_vaut_qualite() {
    for contenu in ["pas du json", "[]", r#"{"encodage":"performance"}"#, r#"{"encodage":3}"#, r#"{"format":"21:9"}"#] {
        let dir = temp_dir();
        std::fs::write(dir.join("sortie.json"), contenu).unwrap();
        let (app, _) = core_in(&dir);
        assert_eq!(app.encoding(), Encoding::Quality, "{contenu}");
    }
    let (app, _) = core_in(&temp_dir());
    for mauvais in ["", "performance", "P4", "p5"] {
        assert_eq!(app.set_encoding(mauvais).unwrap_err().code, "configuration_invalide", "{mauvais:?}");
    }
    assert_eq!(app.encoding(), Encoding::Quality);
}

#[tokio::test]
async fn le_direct_demarre_avec_l_encodage_choisi_et_le_changement_y_est_refuse() {
    let dir = temp_dir();
    let (app, started) = core_in(&dir);
    app.start_stream().await.unwrap();
    assert_eq!(*started.lock().unwrap(), Some(Encoding::Quality));
    let err = app.set_encoding("p4").unwrap_err();
    assert_eq!(err.code, "en_direct");
    assert_eq!(app.encoding(), Encoding::Quality);
    assert_eq!(sortie(&dir), None);
    app.stop_stream();
    for (id, attendu) in [("p4", Encoding::P4), ("p3", Encoding::P3), ("qualite", Encoding::Quality)] {
        app.set_encoding(id).unwrap();
        app.start_stream().await.unwrap();
        assert_eq!(*started.lock().unwrap(), Some(attendu));
        app.stop_stream();
    }
}

#[tokio::test]
async fn l_ecran_choisi_est_donne_au_moteur_meme_en_direct_et_au_lancement_suivant() {
    let dir = temp_dir();
    let engine = FakeEngine::new();
    let recu = engine.screen_choice_handle();
    let app = core_avec(&dir, engine);
    assert_eq!(app.list_screens().selected, None);
    app.set_encoding("p4").unwrap();
    app.start_stream().await.unwrap();
    app.set_screen(Some("ecran-tv".into())).unwrap();
    assert_eq!(recu.lock().unwrap().as_ref().unwrap().id, "ecran-tv");
    assert_eq!(sortie(&dir), Some(serde_json::json!({ "encodage": "p4", "ecran": "ecran-tv", "ecranNom": "LG TV" })));
    // Écran éteint : refusé, choix inchangé.
    assert_eq!(app.set_screen(Some("absent".into())).unwrap_err().code, "configuration_invalide");
    assert_eq!(app.list_screens().selected.unwrap().name, "LG TV");
    drop(app);

    let engine = FakeEngine::new();
    let recu = engine.screen_choice_handle();
    let app = core_avec(&dir, engine);
    app.apply_initial_scene();
    assert_eq!(recu.lock().unwrap().as_ref().unwrap().id, "ecran-tv");
    app.set_screen(None).unwrap();
    assert_eq!(*recu.lock().unwrap(), None);
    assert_eq!(sortie(&dir), Some(serde_json::json!({ "encodage": "p4" })));
}

#[tokio::test]
async fn la_sortie_video_est_enregistree_donnee_au_moteur_et_seule_la_luminosite_hdr_change_en_direct() {
    use studio_core::format::VideoOutput;
    let dir = temp_dir();
    let app = core_avec(&dir, FakeEngine::new());
    assert_eq!(app.video_output(), VideoOutput::default());
    let choix = VideoOutput { height: 720, fps: 30, bitrate_kbps: 4500, hdr_brightness: 0 };
    app.set_video_output(choix).unwrap();
    let attendu = serde_json::json!({ "height": 720, "fps": 30, "bitrateKbps": 4500, "hdrBrightness": 0 });
    assert_eq!(sortie(&dir), Some(serde_json::json!({ "video": attendu })));
    assert_eq!(app.set_video_output(VideoOutput { height: 1440, ..choix }).unwrap_err().code, "configuration_invalide");
    drop(app);

    let engine = FakeEngine::new();
    let recu = engine.video_output_handle();
    let app = core_avec(&dir, engine);
    assert_eq!(*recu.lock().unwrap(), choix, "relu au lancement");
    app.start_stream().await.unwrap();
    for refuse in [VideoOutput { height: 1080, ..choix }, VideoOutput { fps: 60, ..choix }, VideoOutput { bitrate_kbps: 6000, ..choix }] {
        assert_eq!(app.set_video_output(refuse).unwrap_err().code, "en_direct");
    }
    let clair = VideoOutput { hdr_brightness: 40, ..choix };
    app.set_video_output(clair).unwrap();
    assert_eq!(*recu.lock().unwrap(), clair);
    app.stop_stream();
    app.set_video_output(VideoOutput::default()).unwrap();
    assert_eq!(sortie(&dir), None);

    std::fs::write(dir.join("sortie.json"), r#"{"video":{"height":9,"fps":60,"bitrateKbps":6000,"hdrBrightness":0}}"#).unwrap();
    assert_eq!(core_avec(&dir, FakeEngine::new()).video_output(), VideoOutput::default());
}
