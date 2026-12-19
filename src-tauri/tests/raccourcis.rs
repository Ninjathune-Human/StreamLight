//! Commandes des raccourcis clavier globaux des scènes (`get_scene_shortcut_refusals`, `set_scene_shortcuts_suspended`) et
//! champ `shortcut` d'une scène, appelés par l'IPC de Tauri (exécution simulée, sans fenêtre native ni enregistreur réel).

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use serde_json::{json, Value};
use studio_app::{AppCore, AppDeps, AppHost, CoreFactory, HttpChatBackend};
use studio_core::config::Config;
use studio_engine::FakeEngine;
use studio_twitch::auth::MemoryStore;
use studio_twitch::HttpTwitch;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{get_ipc_response, mock_context, noop_assets, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::{WebviewWindow, WebviewWindowBuilder};

static DIRS: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let n = DIRS.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("obs-leger-shell-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Une application et une fenêtre simulées avec les vraies commandes, sur un coeur sans réseau ni moteur réel.
fn window(configured: bool) -> (tauri::App<tauri::test::MockRuntime>, WebviewWindow<tauri::test::MockRuntime>) {
    let dir = temp_dir();
    if configured {
        std::fs::write(
            dir.join("config.json"),
            r#"{"client_id":"abc123","channel_login":"moncanal"}"#,
        )
        .unwrap();
    }
    let scenes = dir.join("scenes.json");
    let factory: CoreFactory = Box::new(move |config: Config| {
        let twitch = Arc::new(HttpTwitch::new(
            "http://127.0.0.1:1".to_string(),
            config.client_id.clone(),
            String::new(),
            String::new(),
            String::new(),
        ));
        let chat = Arc::new(HttpChatBackend::new(twitch.clone()));
        Ok(AppCore::new(AppDeps::new(
            Box::new(FakeEngine::new()),
            twitch,
            chat,
            Arc::new(MemoryStore::default()),
            config,
            scenes.clone(),
        )))
    });
    let host = Arc::new(AppHost::new(dir.join("config.json"), factory, None));
    let app = obs_leger_lib::install(tauri::test::mock_builder(), host)
        .build(mock_context(noop_assets()))
        .expect("application simulée");
    let w = WebviewWindowBuilder::new(&app, "main", Default::default()).build().expect("fenêtre simulée");
    // L'application doit rester en vie autant que la fenêtre.
    (app, w)
}

fn invoke(w: &WebviewWindow<tauri::test::MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    get_ipc_response(
        w,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "http://tauri.localhost".parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|b| b.deserialize::<Value>().unwrap())
}

#[test]
fn les_commandes_des_raccourcis_sont_aiguillees_vers_leur_module() {
    let (_app, w) = window(true);
    assert_eq!(invoke(&w, "get_scene_shortcut_refusals", json!({})).unwrap(), json!([]));
    assert_eq!(invoke(&w, "set_scene_shortcuts_suspended", json!({ "suspended": true })).unwrap(), Value::Null);
    assert_eq!(invoke(&w, "set_scene_shortcuts_suspended", json!({ "suspended": false })).unwrap(), Value::Null);
    // Sans configuration, il n'y a pas de coeur : l'erreur habituelle, pas une commande inconnue.
    let (_app2, w2) = window(false);
    assert_eq!(invoke(&w2, "get_scene_shortcut_refusals", json!({})).unwrap_err()["code"], json!("configuration"));
}

#[test]
fn le_raccourci_d_une_scene_voyage_avec_la_scene_et_un_doublon_est_refuse() {
    let (_app, w) = window(true);
    let scenes = invoke(&w, "list_scenes", json!({})).unwrap();
    assert!(scenes[1].get("shortcut").is_none(), "absent tant qu'il est vide");
    let mut jeu = scenes[1].clone();
    jeu["shortcut"] = json!("Ctrl+Alt+Digit1");
    assert_eq!(invoke(&w, "save_scene", json!({ "scene": jeu })).unwrap(), Value::Null);
    let after = invoke(&w, "list_scenes", json!({})).unwrap();
    assert_eq!(after[1]["shortcut"], json!("Ctrl+Alt+Digit1"));
    let mut pause = after[4].clone();
    pause["shortcut"] = json!("ctrl+alt+digit1");
    assert_eq!(invoke(&w, "save_scene", json!({ "scene": pause.clone() })).unwrap_err()["code"], json!("raccourci_pris"));
    pause["shortcut"] = json!("Ctrl+IntlBackslash");
    assert_eq!(invoke(&w, "save_scene", json!({ "scene": pause })).unwrap_err()["code"], json!("raccourci_invalide"));
}
