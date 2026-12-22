//! Raccourci clavier global de chaque scène (spec 2026-12-19), côté coeur de l'application : champ enregistré avec la
//! scène, ensemble des raccourcis donné à l'enregistreur (ici un faux), suspension pendant la saisie, appui
//! d'un raccourci qui suit le chemin d'une adresse `streamlight://scene/<id>`. Ni Tauri ni Windows.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use studio_app::global_shortcuts::GlobalShortcuts;
use studio_app::{AppCore, AppDeps, AppHost, ChatBackend, CommandError, CoreFactory};
use studio_core::config::Config;
use studio_core::shortcut::Registration;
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

/// Enregistreur simulé : garde chaque ensemble reçu et refuse les scènes demandées.
#[derive(Default)]
struct Recorder {
    calls: Mutex<Vec<Vec<(String, String)>>>,
    refuse: Mutex<Vec<String>>,
}

impl Recorder {
    fn last(&self) -> Vec<(String, String)> {
        self.calls.lock().unwrap().last().cloned().unwrap_or_default()
    }
    fn count(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
}

impl GlobalShortcuts for Recorder {
    fn replace_all(&self, entries: &[Registration]) -> Vec<String> {
        self.calls.lock().unwrap().push(entries.iter().map(|e| (e.scene_id.clone(), e.plugin.clone())).collect());
        let refuse = self.refuse.lock().unwrap().clone();
        entries.iter().filter(|e| refuse.contains(&e.scene_id)).map(|e| e.scene_id.clone()).collect()
    }
}

static DIRS: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let n = DIRS.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("obs-leger-raccourcis-scene-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn deps(dir: &std::path::Path, rec: &Arc<Recorder>) -> AppDeps {
    let mut deps = AppDeps::new(
        Box::new(FakeEngine::new()),
        Arc::new(FakeTwitch),
        Arc::new(FakeChat),
        Arc::new(MemoryStore::default()),
        Config { client_id: "cid".into(), channel_login: "moncanal".into() },
        dir.join("scenes.json"),
    );
    deps.settings.chat_host = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
    deps.settings.chat_port = 0;
    deps.global_shortcuts = Some(rec.clone());
    deps
}

fn core_in(dir: &std::path::Path, rec: &Arc<Recorder>) -> Arc<AppCore> {
    Arc::new(AppCore::new(deps(dir, rec)))
}

fn set_shortcut(app: &AppCore, name: &str, shortcut: Option<&str>) -> Result<(), CommandError> {
    let mut dto = app.list_scenes().into_iter().find(|s| s.name == name).unwrap();
    dto.shortcut = shortcut.map(str::to_string);
    app.save_scene(dto)
}

fn pair(id: &str, plugin: &str) -> (String, String) {
    (id.to_string(), plugin.to_string())
}

#[tokio::test]
async fn au_demarrage_l_enregistreur_recoit_un_ensemble_vide_pour_des_scenes_sans_raccourci() {
    let rec = Arc::new(Recorder::default());
    let app = core_in(&temp_dir(), &rec);
    assert_eq!(rec.count(), 1, "un seul remplacement au démarrage");
    assert!(rec.last().is_empty());
    assert!(app.list_scenes().iter().all(|s| s.shortcut.is_none()));
    assert!(app.shortcut_refusals().is_empty());
}

#[tokio::test]
async fn enregistrer_une_scene_avec_un_raccourci_met_a_jour_l_ensemble_a_enregistrer() {
    let rec = Arc::new(Recorder::default());
    let app = core_in(&temp_dir(), &rec);
    set_shortcut(&app, "Jeu", Some("Ctrl+Alt+Digit1")).unwrap();
    assert_eq!(rec.last(), vec![pair("jeu", "ctrl+alt+Digit1")]);
    set_shortcut(&app, "Pause", Some("F13")).unwrap();
    assert_eq!(rec.last(), vec![pair("jeu", "ctrl+alt+Digit1"), pair("pause", "F13")], "dans l'ordre des scènes");
    // Changer la combinaison remplace l'ancienne, l'effacer la retire.
    set_shortcut(&app, "Jeu", Some("shift+alt+KeyW")).unwrap();
    assert_eq!(rec.last(), vec![pair("jeu", "alt+shift+KeyW"), pair("pause", "F13")]);
    set_shortcut(&app, "Pause", None).unwrap();
    assert_eq!(rec.last(), vec![pair("jeu", "alt+shift+KeyW")]);
    assert_eq!(app.list_scenes().iter().find(|s| s.name == "Jeu").unwrap().shortcut.as_deref(), Some("Alt+Shift+KeyW"), "enregistré sous sa forme canonique");
}

#[tokio::test]
async fn le_raccourci_est_enregistre_avec_la_scene_et_relu_au_lancement_suivant() {
    let dir = temp_dir();
    let rec = Arc::new(Recorder::default());
    let app = core_in(&dir, &rec);
    set_shortcut(&app, "Jeu", Some("Ctrl+Alt+Digit1")).unwrap();
    let text = std::fs::read_to_string(dir.join("profils/p1/scenes.json")).unwrap();
    assert!(text.contains(r#""shortcut": "Ctrl+Alt+Digit1""#) || text.contains(r#""shortcut":"Ctrl+Alt+Digit1""#), "{text}");
    assert_eq!(text.matches("shortcut").count(), 1, "omis des scènes qui n'en ont pas");
    drop(app);
    let rec2 = Arc::new(Recorder::default());
    let app2 = core_in(&dir, &rec2);
    assert_eq!(rec2.last(), vec![pair("jeu", "ctrl+alt+Digit1")], "enregistré dès le démarrage");
    assert_eq!(app2.list_scenes().iter().find(|s| s.name == "Jeu").unwrap().shortcut.as_deref(), Some("Ctrl+Alt+Digit1"));
}

#[tokio::test]
async fn un_ancien_fichier_sans_le_champ_se_lit_tel_quel() {
    let dir = temp_dir();
    std::fs::write(
        dir.join("scenes.json"),
        r#"{"version":2,"scenes":[{"id":"jeu","name":"Jeu","items":[]},{"id":"pause","name":"Pause","items":[],"transition":"tuiles"}]}"#,
    )
    .unwrap();
    let rec = Arc::new(Recorder::default());
    let app = core_in(&dir, &rec);
    let scenes = app.list_scenes();
    assert_eq!(scenes.len(), 2);
    assert!(scenes.iter().all(|s| s.shortcut.is_none()));
    assert_eq!(scenes[1].transition.as_deref(), Some("tuiles"), "le reste est intact");
    assert!(rec.last().is_empty());
}

#[tokio::test]
async fn une_forme_invalide_du_fichier_est_ecartee_sans_rien_enregistrer() {
    let dir = temp_dir();
    std::fs::write(
        dir.join("scenes.json"),
        r#"{"version":2,"scenes":[{"id":"jeu","name":"Jeu","items":[],"shortcut":"Ctrl+IntlBackslash"},{"id":"pause","name":"Pause","items":[],"shortcut":"Alt+Tab"},{"id":"fin","name":"Fin","items":[],"shortcut":"Ctrl+Alt+Digit4"}]}"#,
    )
    .unwrap();
    let rec = Arc::new(Recorder::default());
    let app = core_in(&dir, &rec);
    let s = app.list_scenes();
    assert_eq!((s[0].shortcut.as_deref(), s[1].shortcut.as_deref(), s[2].shortcut.as_deref()), (None, None, Some("Ctrl+Alt+Digit4")));
    assert_eq!(rec.last(), vec![pair("fin", "ctrl+alt+Digit4")]);
}

#[tokio::test]
async fn une_combinaison_deja_prise_par_une_autre_scene_est_refusee_avec_son_nom() {
    let rec = Arc::new(Recorder::default());
    let app = core_in(&temp_dir(), &rec);
    set_shortcut(&app, "Jeu", Some("Ctrl+Alt+Digit2")).unwrap();
    let calls = rec.count();
    let err = set_shortcut(&app, "Pause", Some("ctrl+alt+digit2")).unwrap_err();
    assert_eq!(err.code, "raccourci_pris");
    assert!(err.message.contains("Jeu"), "{}", err.message);
    assert_eq!(app.list_scenes().iter().find(|s| s.name == "Pause").unwrap().shortcut, None, "rien n'est enregistré");
    assert_eq!(rec.count(), calls, "l'enregistreur n'est pas sollicité pour rien");
}

#[tokio::test]
async fn le_message_de_refus_garde_le_nom_colle_a_ses_guillemets() {
    let rec = Arc::new(Recorder::default());
    let app = core_in(&temp_dir(), &rec);
    set_shortcut(&app, "Jeu", Some("Ctrl+Alt+Digit2")).unwrap();
    let err = set_shortcut(&app, "Pause", Some("Ctrl+Alt+Digit2")).unwrap_err();
    // Espaces insécables (U+00A0) à l'intérieur des guillemets : le guillemet ne se sépare pas du nom à la coupure de ligne.
    assert!(err.message.contains("«\u{a0}Jeu\u{a0}»"), "{:?}", err.message);
}

#[tokio::test]
async fn une_combinaison_invalide_est_refusee_a_l_enregistrement() {
    let rec = Arc::new(Recorder::default());
    let app = core_in(&temp_dir(), &rec);
    for (bad, code) in [("Ctrl+IntlBackslash", "raccourci_invalide"), ("Alt+F4", "raccourci_invalide"), ("Meta+KeyA", "raccourci_invalide"), ("", "raccourci_invalide")] {
        let err = set_shortcut(&app, "Jeu", Some(bad)).unwrap_err();
        assert_eq!(err.code, code, "{bad:?}");
    }
    assert_eq!(app.list_scenes().iter().find(|s| s.name == "Jeu").unwrap().shortcut, None);
}

#[tokio::test]
async fn un_refus_de_windows_ne_bloque_rien_et_l_interface_le_sait() {
    let rec = Arc::new(Recorder::default());
    rec.refuse.lock().unwrap().push("jeu".into());
    let app = core_in(&temp_dir(), &rec);
    set_shortcut(&app, "Jeu", Some("Ctrl+Alt+Digit1")).unwrap();
    set_shortcut(&app, "Pause", Some("Ctrl+Alt+Digit2")).unwrap();
    assert_eq!(app.shortcut_refusals(), vec!["jeu".to_string()]);
    assert_eq!(app.list_scenes().iter().find(|s| s.name == "Jeu").unwrap().shortcut.as_deref(), Some("Ctrl+Alt+Digit1"), "la combinaison reste enregistrée");
    // L'autre application la libère : le prochain enregistrement la reprend.
    rec.refuse.lock().unwrap().clear();
    set_shortcut(&app, "Pause", None).unwrap();
    assert!(app.shortcut_refusals().is_empty());
}

#[tokio::test]
async fn pendant_la_saisie_les_raccourcis_sont_suspendus_puis_retablis() {
    let rec = Arc::new(Recorder::default());
    let app = core_in(&temp_dir(), &rec);
    set_shortcut(&app, "Jeu", Some("Ctrl+Alt+Digit1")).unwrap();
    app.set_shortcuts_suspended(true);
    assert!(rec.last().is_empty(), "plus rien d'enregistré pendant la saisie");
    // Un enregistrement de scène pendant la saisie n'enregistre rien non plus.
    set_shortcut(&app, "Pause", Some("F13")).unwrap();
    assert!(rec.last().is_empty());
    app.set_shortcuts_suspended(false);
    assert_eq!(rec.last(), vec![pair("jeu", "ctrl+alt+Digit1"), pair("pause", "F13")]);
    // Suspendre ou rétablir deux fois ne fait rien de plus.
    let n = rec.count();
    app.set_shortcuts_suspended(false);
    assert_eq!(rec.count(), n);
}

// ---------------------------------------------------------------------------------------------
// Appui d'un raccourci : le chemin d'une adresse streamlight://scene/<id>

fn host_in(dir: PathBuf, rec: Arc<Recorder>) -> Arc<AppHost> {
    std::fs::write(dir.join("config.json"), r#"{"client_id":"abc123XYZ","channel_login":"moncanal"}"#).unwrap();
    let scenes = dir.join("scenes.json");
    let factory: CoreFactory = Box::new(move |config: Config| {
        let mut d = deps(scenes.parent().unwrap(), &rec);
        d.config = config;
        Ok(AppCore::new(d))
    });
    Arc::new(AppHost::new(dir.join("config.json"), factory, None))
}

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[tokio::test]
async fn un_appui_produit_la_meme_demande_de_scene_qu_une_adresse() {
    let host = host_in(temp_dir(), Arc::new(Recorder::default()));
    assert!(host.scene_url_received(&args(&["x.exe", "streamlight://scene/pause"])));
    let par_adresse = host.take_scene_request();
    assert!(host.scene_shortcut_event("pause", true), "un appui demande la scène");
    let par_appui = host.take_scene_request();
    assert_eq!(par_adresse.as_deref(), Some("Pause"));
    assert_eq!(par_appui, par_adresse);
    assert_eq!(host.take_scene_request(), None, "la demande est consommée");
}

#[tokio::test]
async fn chaque_appui_demande_la_scene_meme_a_10_ms_d_intervalle_avec_ctrl_maintenu() {
    let host = host_in(temp_dir(), Arc::new(Recorder::default()));
    // Ctrl maintenu : 1, 2, 1. Les relâchements n'arrivent que pour la touche principale.
    let suite = [("jeu", true, "Jeu"), ("jeu", false, ""), ("pause", true, "Pause"), ("pause", false, ""), ("jeu", true, "Jeu")];
    for (id, appui, attendu) in suite {
        assert_eq!(host.scene_shortcut_event(id, appui), appui, "{id} {appui}");
        if appui {
            assert_eq!(host.take_scene_request().as_deref(), Some(attendu));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(host.take_scene_request(), None);
}

#[tokio::test]
async fn deux_appuis_sans_relachement_entre_eux_font_deux_demandes() {
    let host = host_in(temp_dir(), Arc::new(Recorder::default()));
    assert!(host.scene_shortcut_event("jeu", true));
    assert_eq!(host.take_scene_request().as_deref(), Some("Jeu"));
    assert!(host.scene_shortcut_event("jeu", true));
    assert_eq!(host.take_scene_request().as_deref(), Some("Jeu"));
}

#[tokio::test]
async fn un_relachement_seul_ne_demande_rien() {
    let host = host_in(temp_dir(), Arc::new(Recorder::default()));
    assert!(!host.scene_shortcut_event("jeu", false));
    assert_eq!(host.take_scene_request(), None);
}

#[tokio::test]
async fn un_appui_sur_une_scene_inconnue_ne_montre_rien() {
    let host = host_in(temp_dir(), Arc::new(Recorder::default()));
    assert!(host.scene_shortcut_event("n-existe-pas", true));
    assert_eq!(host.take_scene_request(), None, "comme une adresse de scène inconnue : une ligne au journal");
}
