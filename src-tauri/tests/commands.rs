//! Les commandes de la fenêtre, appelées par le mécanisme d'IPC de Tauri (exécution simulée, sans
//! fenêtre native) : noms de commandes, clés d'arguments en camelCase et forme des erreurs.
//!
//! Ces tests ne sont pas exécutés sous Linux (Tauri y demande webkit2gtk). La CI Windows les compile
//! toujours, et tente de les lancer (`cargo test --manifest-path src-tauri/Cargo.toml`) dans une étape
//! non bloquante, après avoir copié les binaires OBS à côté d'eux. Aucune exécution n'a encore eu lieu.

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
fn les_commandes_du_contrat_repondent_avec_les_formes_attendues() {
    let (_app, w) = window(true);
    let scenes = invoke(&w, "list_scenes", json!({})).unwrap();
    let first = scenes[0]["name"].as_str().unwrap().to_string();
    assert!(scenes[0]["items"].is_array());

    assert_eq!(invoke(&w, "apply_scene", json!({ "name": first })).unwrap(), Value::Null);
    assert_eq!(invoke(&w, "set_volume", json!({ "channel": "Mic", "v": 0.5 })).unwrap(), Value::Null);
    let v = invoke(&w, "get_volume", json!({ "channel": "Mic" })).unwrap();
    assert!((v.as_f64().unwrap() - 0.5).abs() < 1e-6, "{v}");
    assert_eq!(invoke(&w, "save_scene", json!({ "scene": scenes[0] })).unwrap(), Value::Null);
    assert_eq!(invoke(&w, "stop_stream", json!({})).unwrap(), Value::Null);

    let stats = invoke(&w, "get_stats", json!({})).unwrap();
    for k in ["viewers", "uptimeSecs", "engine"] {
        assert!(stats.get(k).is_some(), "{k} absent de {stats}");
    }
    let status = invoke(&w, "get_status", json!({})).unwrap();
    for k in ["streaming", "webcamPresent", "loggedIn", "currentScene"] {
        assert!(status.get(k).is_some(), "{k} absent de {status}");
    }
    assert_eq!(status["loggedIn"], json!(false));
    assert_eq!(invoke(&w, "get_config", json!({})).unwrap()["configured"], json!(true));
}

#[test]
fn une_erreur_rejette_avec_un_code_et_un_message() {
    let (_app, w) = window(true);
    let err = invoke(&w, "apply_scene", json!({ "name": "scène qui n'existe pas" })).unwrap_err();
    assert_eq!(err["code"], json!("scene_inconnue"), "{err}");
    assert!(err["message"].as_str().is_some_and(|m| !m.is_empty()), "{err}");
    let err = invoke(&w, "chat_pairing", json!({})).unwrap_err();
    assert_eq!(err["code"], json!("non_connecte"), "{err}");
}

#[test]
fn le_premier_lancement_demande_la_configuration_puis_l_accepte_en_camel_case() {
    let (_app, w) = window(false);
    let c = invoke(&w, "get_config", json!({})).unwrap();
    assert_eq!(c["configured"], json!(false));
    let err = invoke(&w, "list_scenes", json!({})).unwrap_err();
    assert_eq!(err["code"], json!("configuration"), "{err}");

    // Clés en snake_case : refusées (Tauri attend des clés camelCase pour les paramètres snake_case).
    assert!(invoke(&w, "set_config", json!({ "client_id": "abc123", "channel_login": "moncanal" })).is_err());
    assert_eq!(
        invoke(&w, "set_config", json!({ "clientId": "abc123", "channelLogin": "MonCanal" })).unwrap(),
        Value::Null
    );
    let c = invoke(&w, "get_config", json!({})).unwrap();
    assert_eq!(c["configured"], json!(true));
    assert_eq!(c["channelLogin"], json!("moncanal"));
    assert!(invoke(&w, "list_scenes", json!({})).unwrap().is_array());
}

#[test]
fn update_config_modifie_la_configuration_en_camel_case_et_dit_si_la_connexion_est_coupee() {
    let (_app, w) = window(true);
    assert!(invoke(&w, "update_config", json!({ "client_id": "nouveau789", "channel_login": "x" })).is_err());
    // Même identifiant : la connexion n'est pas touchée.
    assert_eq!(
        invoke(&w, "update_config", json!({ "clientId": "abc123", "channelLogin": "AutreCanal" })).unwrap(),
        json!(false)
    );
    assert_eq!(invoke(&w, "get_config", json!({})).unwrap()["channelLogin"], json!("autrecanal"));
    // Autre identifiant : connexion coupée.
    assert_eq!(
        invoke(&w, "update_config", json!({ "clientId": "nouveau789", "channelLogin": "autrecanal" })).unwrap(),
        json!(true)
    );
    assert_eq!(invoke(&w, "get_config", json!({})).unwrap()["clientId"], json!("nouveau789"));
    let err = invoke(&w, "update_config", json!({ "clientId": "", "channelLogin": "x" })).unwrap_err();
    assert_eq!(err["code"], json!("configuration_invalide"), "{err}");
}

#[test]
fn set_result_frame_prend_le_rectangle_en_camel_case_et_get_preview_n_existe_plus() {
    let (_app, w) = window(true);
    assert!(invoke(&w, "set_result_frame", json!({ "x": 10, "y": 20, "width": 640 })).is_err(), "tous les champs sont obligatoires");
    // Masqué ou de taille nulle : accepté sans rien créer, sur toute plateforme.
    invoke(&w, "set_result_frame", json!({ "x": 10, "y": 20, "width": 640, "height": 360, "visible": false })).unwrap();
    invoke(&w, "set_result_frame", json!({ "x": 0, "y": 0, "width": 0, "height": 0, "visible": true })).unwrap();
    assert!(invoke(&w, "get_preview", json!({ "item": 0, "reset": false })).is_err(), "l'aperçu JPEG est supprimé");
}

#[test]
fn une_commande_inconnue_est_refusee() {
    let (_app, w) = window(true);
    assert!(invoke(&w, "commande_qui_n_existe_pas", json!({})).is_err());
}

#[test]
fn list_webcams_et_set_webcam_prennent_name_en_camel_case() {
    let (_app, w) = window(true);
    let l = invoke(&w, "list_webcams", json!({})).unwrap();
    assert!(l.get("devices").is_some() && l.get("selected").is_some(), "{l}");
    invoke(&w, "set_webcam", json!({ "name": "Elgato Facecam" })).unwrap();
    assert_eq!(invoke(&w, "list_webcams", json!({})).unwrap()["selected"], json!("Elgato Facecam"));
    invoke(&w, "set_webcam", json!({ "name": null })).unwrap();
    assert_eq!(invoke(&w, "list_webcams", json!({})).unwrap()["selected"], json!(null));
}

#[test]
fn list_screens_et_set_screen_prennent_id_et_refusent_un_ecran_absent() {
    let (_app, w) = window(true);
    let l = invoke(&w, "list_screens", json!({})).unwrap();
    assert_eq!(l["selected"], json!(null));
    let tv = l["devices"][1].clone();
    invoke(&w, "set_screen", json!({ "id": tv["id"] })).unwrap();
    assert_eq!(invoke(&w, "list_screens", json!({})).unwrap()["selected"], tv);
    assert!(invoke(&w, "set_screen", json!({ "id": "absent" })).is_err());
    invoke(&w, "set_screen", json!({ "id": null })).unwrap();
    assert_eq!(invoke(&w, "list_screens", json!({})).unwrap()["selected"], json!(null));
}

#[test]
fn set_video_output_prend_video_et_le_statut_le_rend_en_camel_case() {
    let (_app, w) = window(true);
    let avant = invoke(&w, "get_status", json!({})).unwrap()["video"].clone();
    let video = json!({ "height": 720, "fps": 30, "bitrateKbps": 4500, "hdrBrightness": 20 });
    invoke(&w, "set_video_output", json!({ "video": video })).unwrap();
    assert_eq!(invoke(&w, "get_status", json!({})).unwrap()["video"], video);
    assert!(invoke(&w, "set_video_output", json!({ "video": { "height": 721, "fps": 30, "bitrateKbps": 4500, "hdrBrightness": 0 } })).is_err());
    invoke(&w, "set_video_output", json!({ "video": avant })).unwrap();
}

#[test]
fn set_output_format_prend_format_et_le_statut_le_rend_en_camel_case() {
    let (_app, w) = window(true);
    invoke(&w, "set_output_format", json!({ "format": "21:9" })).unwrap();
    assert_eq!(invoke(&w, "get_status", json!({})).unwrap()["outputFormat"], json!("21:9"));
    assert!(invoke(&w, "set_output_format", json!({ "format": "5:4" })).is_err());
    invoke(&w, "set_output_format", json!({ "format": "16:9" })).unwrap();
}

#[test]
fn set_webcam_image_prend_ses_trois_reglages_et_list_webcams_les_rend() {
    let (_app, w) = window(true);
    invoke(&w, "set_webcam_image", json!({ "brightness": 10, "contrast": -20, "warmth": 30, "tint": -40 })).unwrap();
    let l = invoke(&w, "list_webcams", json!({})).unwrap();
    assert_eq!(l["image"], json!({ "brightness": 10, "contrast": -20, "warmth": 30, "tint": -40 }), "{l}");
    invoke(&w, "set_webcam_image", json!({ "brightness": 0, "contrast": 0, "warmth": 0, "tint": 0 })).unwrap();
}

#[test]
fn close_preview_window_sans_fenetre_ne_fait_rien() {
    let (_app, w) = window(true);
    invoke(&w, "close_preview_window", json!({})).unwrap();
}

#[test]
fn les_commandes_de_profils_ont_leurs_cles_camel_case() {
    let (_app, w) = window(true);
    let l = invoke(&w, "list_profiles", json!({})).unwrap();
    assert_eq!(l["profiles"][0]["name"], json!("Mon profil"), "{l}");
    assert!(l.get("active").is_some() && l["status"]["state"] == json!("idle"), "{l}");
    let c = invoke(&w, "create_profile", json!({})).unwrap();
    let id = c["active"].as_str().expect("profil actif").to_string();
    assert_eq!(c["profiles"][1]["name"], json!("Nouveau profil"), "{c}");
    assert!(c["profiles"][1].get("category").is_some() && c["profiles"][1].get("tags").is_some(), "{c}");
    // Sans jeton ni réseau : l'envoi dit pourquoi, il ne plante pas.
    assert_eq!(c["status"]["state"], json!("failed"), "{c}");
    let t = invoke(&w, "set_profile_title", json!({ "title": "ARC Raiders" })).unwrap();
    assert_eq!(t["profiles"][1]["title"], json!("ARC Raiders"), "{t}");
    let g = invoke(&w, "set_profile_category", json!({ "category": { "id": "1", "name": "ARC Raiders", "boxArtUrl": "https://static-cdn.jtvnw.net/ttv-boxart/1-52x72.jpg" } })).unwrap();
    assert_eq!(g["profiles"][1]["category"]["boxArtUrl"], json!("https://static-cdn.jtvnw.net/ttv-boxart/1-52x72.jpg"), "{g}");
    let k = invoke(&w, "set_profile_tags", json!({ "tags": ["FPS", "Coop"] })).unwrap();
    assert_eq!(k["profiles"][1]["tags"], json!(["FPS", "Coop"]), "{k}");
    invoke(&w, "rename_profile", json!({ "id": id, "name": "ARC" })).unwrap();
    let d = invoke(&w, "duplicate_profile", json!({ "id": id })).unwrap();
    assert_eq!(d["profiles"].as_array().unwrap().len(), 3, "{d}");
    invoke(&w, "select_profile", json!({ "id": id })).unwrap();
    assert!(invoke(&w, "send_profile", json!({})).unwrap().get("status").is_some());
    assert_eq!(invoke(&w, "search_categories", json!({ "query": "  " })).unwrap(), json!([]));
    assert_eq!(invoke(&w, "get_box_art", json!({ "url": "https://exemple.org/x.jpg" })).unwrap(), json!(null));
    // Le profil actif ne se supprime pas ; un autre profil choisi, il se supprime.
    assert_eq!(invoke(&w, "delete_profile", json!({ "id": id })).unwrap_err()["code"], json!("profil_actif"));
    invoke(&w, "select_profile", json!({ "id": "p1" })).unwrap();
    let x = invoke(&w, "delete_profile", json!({ "id": id })).unwrap();
    assert_eq!(x["active"], json!("p1"), "{x}");
    assert_eq!(x["profiles"].as_array().unwrap().len(), 2, "{x}");
    assert!(invoke(&w, "delete_profile", json!({ "id": "zzz" })).is_err());
}

#[test]
fn la_sortie_vocal_a_ses_commandes_et_ses_cles_camel_case() {
    let (_app, w) = window(true);
    let l = invoke(&w, "list_voice_outputs", json!({})).unwrap();
    assert!(l.get("devices").is_some() && l.get("selected").is_some(), "{l}");
    invoke(&w, "set_voice_output", json!({ "name": "JBL QUANTUM600 CHAT" })).unwrap();
    assert_eq!(invoke(&w, "list_voice_outputs", json!({})).unwrap()["selected"], json!("JBL QUANTUM600 CHAT"));
    invoke(&w, "set_muted", json!({ "channel": "Voice", "muted": true })).unwrap();
    let lv = invoke(&w, "get_levels", json!({})).unwrap();
    assert_eq!(lv["voiceMuted"], json!(true), "{lv}");
    assert!(lv.get("voice").is_some() && lv.get("voiceChosen").is_some() && lv.get("voiceAvailable").is_some(), "{lv}");
    invoke(&w, "set_voice_output", json!({ "name": null })).unwrap();
}

#[test]
fn micro_muet_et_niveaux_ont_les_bonnes_cles_camel_case() {
    let (_app, w) = window(true);
    let l = invoke(&w, "list_microphones", json!({})).unwrap();
    assert!(l.get("devices").is_some() && l.get("selected").is_some(), "{l}");
    invoke(&w, "set_microphone", json!({ "name": "Microphone (NVIDIA Broadcast)" })).unwrap();
    assert_eq!(invoke(&w, "list_microphones", json!({})).unwrap()["selected"], json!("Microphone (NVIDIA Broadcast)"));
    invoke(&w, "set_muted", json!({ "channel": "Mic", "muted": true })).unwrap();
    let lv = invoke(&w, "get_levels", json!({})).unwrap();
    assert_eq!(lv["micMuted"], json!(true), "{lv}");
    assert!(lv.get("available").is_some() && lv.get("desktopMuted").is_some());
}

#[test]
fn musique_list_music_add_music_remove_music_et_canal_music_ont_les_bonnes_formes() {
    let (_app, w) = window(true);
    let list = invoke(&w, "list_music", json!({})).unwrap();
    assert!(list.is_array(), "{list}");
    invoke(&w, "set_volume", json!({ "channel": "Music", "v": 0.25 })).unwrap();
    let v = invoke(&w, "get_volume", json!({ "channel": "Music" })).unwrap();
    assert!((v.as_f64().unwrap() - 0.25).abs() < 1e-6, "{v}");
    invoke(&w, "set_muted", json!({ "channel": "Music", "muted": true })).unwrap();
    let lv = invoke(&w, "get_levels", json!({})).unwrap();
    assert_eq!(lv["musicMuted"], json!(true), "{lv}");
    assert!(lv.get("music").is_some() && lv.get("musicAvailable").is_some(), "{lv}");
    let refused = invoke(&w, "add_music", json!({ "paths": ["note.txt"] })).unwrap_err();
    assert_eq!(refused["code"], json!("musique"), "{refused}");
    let refused = invoke(&w, "remove_music", json!({ "file": "../a.mp3", "scene": "" })).unwrap_err();
    assert_eq!(refused["code"], json!("musique"), "{refused}");
}

#[test]
fn mise_a_jour_get_update_a_les_bonnes_cles_et_installer_sans_version_connue_est_refuse() {
    let (_app, w) = window(true);
    let u = invoke(&w, "get_update", json!({})).unwrap();
    for k in ["current", "available", "phase", "percent", "blocked", "error", "installed", "check"] {
        assert!(u.get(k).is_some(), "{k} absent de {u}");
    }
    assert_eq!(u["phase"], json!("idle"));
    assert_eq!(u["available"], Value::Null);
    assert_eq!(u["blocked"], json!(false));
    // Aucune recherche n'a eu lieu : il n'y a rien à installer, et rien n'est lancé.
    let e = invoke(&w, "install_update", json!({})).unwrap_err();
    assert_eq!(e["code"], json!("mise_a_jour"), "{e}");
}

#[test]
fn raccourcis_scene_shortcut_set_scene_icon_open_shortcuts_folder_et_take_scene_request() {
    let (_app, w) = window(true);
    let scenes = invoke(&w, "list_scenes", json!({})).unwrap();
    let id = scenes[1]["id"].as_str().expect("chaque scène a un identifiant").to_string();
    assert_eq!(id, "jeu");
    // Le fichier à glisser existe et pointe la scène.
    let path = invoke(&w, "scene_shortcut", json!({ "id": id })).unwrap();
    let text = std::fs::read_to_string(path.as_str().unwrap()).unwrap();
    assert!(text.contains("URL=streamlight://scene/jeu"), "{text}");
    assert_eq!(invoke(&w, "scene_shortcut", json!({ "id": "inconnu" })).unwrap_err()["code"], json!("scene_inconnue"));
    // Icône : un PNG de 1 x 1 pixel est accepté (conteneur ICO), autre chose est refusé.
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
    assert_eq!(invoke(&w, "set_scene_icon", json!({ "id": "jeu", "png": png })).unwrap(), Value::Null);
    assert_eq!(invoke(&w, "set_scene_icon", json!({ "id": "jeu", "png": "AAAA" })).unwrap_err()["code"], json!("icone"));
    // Une adresse qui n'est jamais arrivée ne demande rien.
    assert_eq!(invoke(&w, "take_scene_request", json!({})).unwrap(), Value::Null);
    let opened = invoke(&w, "open_shortcuts_folder", json!({}));
    if cfg!(windows) {
        assert!(opened.is_ok(), "{opened:?}");
    } else {
        assert_eq!(opened.unwrap_err()["code"], json!("dossier_raccourcis"));
    }
}

#[test]
fn delete_scene_prend_le_nom_de_la_scene_et_refuse_une_inconnue() {
    let (_app, w) = window(true);
    let scenes = invoke(&w, "list_scenes", json!({})).unwrap();
    let n = scenes.as_array().unwrap().len();
    let last = scenes[n - 1]["name"].as_str().unwrap().to_string();
    assert_eq!(invoke(&w, "delete_scene", json!({ "name": last })).unwrap(), Value::Null);
    assert_eq!(invoke(&w, "list_scenes", json!({})).unwrap().as_array().unwrap().len(), n - 1);
    assert!(invoke(&w, "delete_scene", json!({ "name": "Inconnue" })).is_err());
}
