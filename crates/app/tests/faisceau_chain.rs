//! Enchaînement du thème Faisceau et transitions de scène Rubans, Vent de sable, Éclat de soleil, côté coeur de
//! l'application : réglage enregistré et relu, transmis au moteur ; style de la transition donné au moteur.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use studio_app::{AppCore, AppDeps, ChatBackend};
use studio_core::config::Config;
use studio_core::shader::Chain;
use studio_engine::FakeEngine;
use studio_twitch::auth::MemoryStore;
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
    let d = std::env::temp_dir().join(format!("obs-leger-chain-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Rig {
    app: Arc<AppCore>,
    chain: Arc<Mutex<Chain>>,
    styles: Arc<Mutex<Vec<String>>>,
    dir: PathBuf,
}

fn rig_in(dir: PathBuf) -> Rig {
    let engine = FakeEngine::new();
    let chain = engine.theme_chain_handle();
    let styles = engine.shader_styles_handle();
    let mut deps = AppDeps::new(
        Box::new(engine),
        Arc::new(FakeTwitch),
        Arc::new(FakeChat),
        Arc::new(MemoryStore::default()),
        Config { client_id: "cid".into(), channel_login: "moncanal".into() },
        dir.join("scenes.json"),
    );
    deps.settings.chat_host = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
    deps.settings.chat_port = 0;
    deps.settings.builtin_theme_dirs = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../themes")];
    deps.settings.builtin_transition_dirs = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../transitions")];
    deps.settings.builtin_alert_dirs = Vec::new();
    Rig { app: Arc::new(AppCore::new(deps)), chain, styles, dir }
}

fn rig() -> Rig {
    rig_in(temp_dir())
}

#[tokio::test]
async fn l_enchainement_par_defaut_est_rubans_et_le_moteur_le_connait() {
    let r = rig();
    assert_eq!(r.app.get_theme_chain().chain, "rubans");
    assert_eq!(*r.chain.lock().unwrap(), Chain::Rubans);
}

#[tokio::test]
async fn le_choix_est_transmis_au_moteur_enregistre_et_relu_au_lancement_suivant() {
    let r = rig();
    r.app.set_theme_chain("sable").unwrap();
    assert_eq!(r.app.get_theme_chain().chain, "sable");
    assert_eq!(*r.chain.lock().unwrap(), Chain::Sable);
    assert!(r.dir.join("profils/p1/enchainement.json").is_file());
    // Relance sur les mêmes fichiers : le moteur reçoit le choix avant la première scène.
    let r2 = rig_in(r.dir.clone());
    assert_eq!(r2.app.get_theme_chain().chain, "sable");
    assert_eq!(*r2.chain.lock().unwrap(), Chain::Sable);
    r2.app.set_theme_chain("lumiere").unwrap();
    assert_eq!(*r2.chain.lock().unwrap(), Chain::Lumiere);
}

#[tokio::test]
async fn un_enchainement_inconnu_est_refuse_et_ne_change_rien() {
    let r = rig();
    r.app.set_theme_chain("lumiere").unwrap();
    let e = r.app.set_theme_chain("magie").unwrap_err();
    assert_eq!(e.code, "configuration_invalide");
    assert_eq!(r.app.get_theme_chain().chain, "lumiere");
    assert_eq!(*r.chain.lock().unwrap(), Chain::Lumiere);
}

#[tokio::test]
async fn le_dto_est_en_camel_case() {
    let r = rig();
    let v = serde_json::to_value(r.app.get_theme_chain()).unwrap();
    assert_eq!(v, serde_json::json!({ "chain": "rubans" }));
}

#[tokio::test]
async fn chaque_transition_de_scene_donne_son_style_au_moteur() {
    for id in ["rubans", "sable", "lumiere", "faisceau"] {
        let r = rig();
        let mut dto = r.app.list_scenes().into_iter().find(|s| s.name == "Jeu").unwrap();
        dto.transition = Some(id.to_string());
        r.app.save_scene(dto).unwrap();
        r.app.apply_scene("Démarrage").unwrap();
        assert!(r.styles.lock().unwrap().is_empty(), "première scène : coupe franche");
        r.app.apply_scene("Jeu").unwrap();
        assert_eq!(r.styles.lock().unwrap().as_slice(), [id.to_string()], "{id}");
    }
}
