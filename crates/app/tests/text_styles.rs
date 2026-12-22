//! Style des textes côté coeur de l'application : migration des anciens calques, lecture et écriture du style
//! (champs facultatifs), enregistrement, image dessinée pour la vue Plan (la même que celle de l'antenne).

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use studio_app::{AppCore, AppDeps, ChatBackend, ItemKindDto, SceneDto, StyledSceneDto, TextPreviewRequest, TextStyleDto};
use studio_core::scene::ItemKind;
use studio_core::text_style::TextAlign;
use studio_core::config::Config;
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
    let d = std::env::temp_dir().join(format!("obs-leger-textes-app-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Rig {
    app: Arc<AppCore>,
    fonts: Arc<Mutex<Vec<studio_engine::AppliedText>>>,
    dir: PathBuf,
}

fn rig_in(dir: PathBuf) -> Rig {
    let engine = FakeEngine::new();
    let fonts = engine.text_fonts_handle();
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
    deps.settings.builtin_transition_dirs = Vec::new();
    deps.settings.builtin_alert_dirs = Vec::new();
    Rig { app: Arc::new(AppCore::new(deps)), fonts, dir }
}

fn rig() -> Rig {
    rig_in(temp_dir())
}

fn styled(r: &Rig, name: &str) -> StyledSceneDto {
    r.app.list_scenes_styled().into_iter().find(|s| s.scene.name == name).expect("scène")
}

fn text_items(s: &StyledSceneDto) -> Vec<(usize, Option<TextStyleDto>)> {
    s.scene
        .items
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i.kind, ItemKindDto::Text { .. } | ItemKindDto::Countdown { .. }))
        .map(|(n, _)| (n, s.styles.get(n).cloned().flatten()))
        .collect()
}

#[tokio::test]
async fn les_calques_livres_recoivent_une_taille_au_premier_chargement_sans_rien_ecrire_sur_le_disque() {
    let r = rig();
    for scene in ["Démarrage", "Pause", "Fin"] {
        let s = styled(&r, scene);
        let items = text_items(&s);
        assert!(!items.is_empty(), "{scene}");
        for (n, st) in items {
            let st = st.unwrap_or_else(|| panic!("{scene} #{n} : style absent"));
            let size = st.size.expect("taille");
            assert!((8.0..=400.0).contains(&size), "{scene} #{n} : {size}");
            assert_eq!(st.font.as_deref(), Some("Segoe UI"));
            assert_eq!(st.bold, Some(true));
        }
    }
    assert!(!r.dir.join("profils/p1/scenes.json").exists(), "premier lancement : rien n'est écrit tant que rien ne change");
    // Au premier enregistrement, le fichier reçoit toutes les scènes avec leurs tailles : une relance ne recalcule rien.
    r.app.save_scene(styled(&r, "Jeu").scene).unwrap();
    let disk = std::fs::read_to_string(r.dir.join("profils/p1/scenes.json")).unwrap();
    assert!(disk.contains("\"styles\""), "{disk}");
    let again = rig_in(r.dir.clone());
    assert_eq!(serde_json::to_value(styled(&again, "Fin")).unwrap(), serde_json::to_value(styled(&r, "Fin")).unwrap());
}

#[tokio::test]
async fn la_taille_migree_tient_sur_une_ligne_dans_le_cadre_de_l_ancien_calque() {
    // Le titre de Démarrage : cadre de 80 % de 1920 sur 16 % de 1080.
    let r = rig();
    let s = styled(&r, "Démarrage");
    let (n, st) = text_items(&s).into_iter().next().unwrap();
    let size = st.unwrap().size.unwrap() as u32;
    assert!(size <= 173, "{size}");
    let applied = r.app.apply_scene("Démarrage");
    assert!(applied.is_ok());
    let v = r.fonts.lock().unwrap().clone();
    let titre = v.iter().find(|t| t.text == "Le direct commence bientôt").expect("titre");
    assert_eq!(titre.size, size);
    assert_eq!(titre.lines, 1, "l'ancien affichage était sur une seule ligne (calque {n})");
}

#[tokio::test]
async fn l_ancien_format_reste_lisible_et_la_forme_ancienne_n_a_pas_de_style() {
    // Un fichier d'avant ce lot : aucun champ de style.
    let dir = temp_dir();
    std::fs::write(
        dir.join("scenes.json"),
        r#"{"version":2,"scenes":[{"id":"a","name":"A","items":[
            {"kind":{"type":"Text","text":"Ancien"},"transform":{"x":0.1,"y":0.1,"w":0.5,"h":0.2}},
            {"kind":{"type":"Countdown","durationSecs":90},"transform":{"x":0.1,"y":0.4,"w":0.5,"h":0.2}}]}]}"#,
    )
    .unwrap();
    let r = rig_in(dir);
    // Lue par l'ancienne forme : les champs de style sont simplement ignorés.
    let plain = r.app.list_scenes();
    assert_eq!(plain.len(), 1);
    let json = serde_json::to_value(&plain[0]).unwrap();
    assert_eq!(json["items"][0]["kind"], serde_json::json!({ "type": "Text", "text": "Ancien" }));
    assert_eq!(json["items"][1]["kind"], serde_json::json!({ "type": "Countdown", "durationSecs": 90 }));
    // Un fichier existant est réécrit tout de suite avec les tailles calculées.
    let disk: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(r.dir.join("profils/p1/scenes.json")).unwrap()).unwrap();
    assert!(disk["scenes"][0]["styles"][0]["size"].is_number(), "{disk}");
    let s = styled(&r, "A");
    assert!(s.styles[0].as_ref().unwrap().size.is_some() && s.styles[1].as_ref().unwrap().size.is_some());
    // Le fichier réécrit se relit avec la forme ancienne du DTO.
    let disk: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(r.dir.join("profils/p1/scenes.json")).unwrap()).unwrap();
    let old: SceneDto = serde_json::from_value(disk["scenes"][0].clone()).unwrap();
    assert_eq!(old.items.len(), 2);
}

#[tokio::test]
async fn les_champs_de_style_sont_tous_facultatifs_et_bornes() {
    let json = r##"{"id":"s","name":"S","items":[
        {"kind":{"type":"Text","text":"x"},"transform":{"x":0,"y":0,"w":1,"h":0.1}},
        {"kind":{"type":"Text","text":"y"},"transform":{"x":0,"y":0.2,"w":1,"h":0.1}},
        {"kind":{"type":"Screen"},"transform":{"x":0,"y":0,"w":1,"h":1}}],
        "styles":[{"size":5000,"color":"#ABC","align":"bizarre","font":"  "},{"italic":true},{"size":40}]}"##;
    let dto: StyledSceneDto = serde_json::from_str(json).unwrap();
    let scene = dto.into_scene().unwrap();
    let ItemKind::Text(a) = &scene.items[0].kind else { panic!() };
    assert_eq!(a.style.size, Some(400), "bornée");
    assert_eq!(a.style.color.as_deref(), Some("#aabbcc"));
    assert_eq!(a.style.align, TextAlign::Center, "alignement inconnu : par défaut");
    assert_eq!(a.style.font, "Segoe UI", "police vide : par défaut");
    let ItemKind::Text(b) = &scene.items[1].kind else { panic!() };
    assert_eq!(b.style.size, None);
    assert!(b.style.italic && b.style.bold, "les autres réglages gardent leur défaut");
    // Un style donné à un calque qui n'est pas un texte est ignoré.
    assert_eq!(scene.items[2].kind, ItemKind::Screen);
}

#[tokio::test]
async fn un_style_enregistre_est_relu_applique_au_moteur_et_ecrit_sur_le_disque() {
    let r = rig();
    r.app.apply_scene("Fin").unwrap();
    let mut dto = styled(&r, "Fin");
    let (n, _) = text_items(&dto)[0].clone();
    dto.styles.resize(dto.scene.items.len(), None);
    dto.styles[n] = Some(TextStyleDto {
        size: Some(90.0),
        font: Some("Archivo".into()),
        bold: Some(false),
        italic: Some(true),
        underline: Some(true),
        color: Some("#FF8800".into()),
        align: Some("right".into()),
    });
    r.app.save_scene_styled(dto).unwrap();
    let back = styled(&r, "Fin").styles[n].clone().unwrap();
    assert_eq!((back.size, back.font.as_deref(), back.bold, back.italic, back.underline), (Some(90.0), Some("Archivo"), Some(false), Some(true), Some(true)));
    assert_eq!((back.color.as_deref(), back.align.as_deref()), (Some("#ff8800"), Some("right")));
    // La scène est à l'antenne : le moteur a reçu le style.
    let v = r.fonts.lock().unwrap().clone();
    let t = v.iter().find(|t| t.size == 90).expect("texte à 90");
    assert_eq!((t.face.as_str(), t.color, t.style.italic, t.style.underline), ("Archivo", [255, 136, 0], true, true));
    // Relance : tout est relu du disque.
    let again = rig_in(r.dir.clone());
    assert_eq!(styled(&again, "Fin").styles[n], styled(&r, "Fin").styles[n]);
}

#[tokio::test]
async fn un_compte_a_rebours_recoit_les_memes_reglages() {
    let r = rig();
    let mut dto = styled(&r, "Pause");
    let (n, _) = text_items(&dto).into_iter().find(|(n, _)| matches!(dto.scene.items[*n].kind, ItemKindDto::Countdown { .. })).unwrap();
    dto.styles.resize(dto.scene.items.len(), None);
    dto.styles[n] = Some(TextStyleDto { size: Some(150.0), font: Some("Archivo".into()), underline: Some(true), ..TextStyleDto::default() });
    r.app.save_scene_styled(dto).unwrap();
    r.app.apply_scene("Pause").unwrap();
    let v = r.fonts.lock().unwrap().clone();
    let c = v.iter().find(|t| t.countdown).unwrap();
    assert_eq!((c.size, c.face.as_str(), c.style.underline), (150, "Archivo", true));
}

#[tokio::test]
async fn l_ancienne_commande_d_enregistrement_ne_perd_pas_le_style() {
    let r = rig();
    let before = styled(&r, "Fin");
    // Forme ancienne : sans style. Le style déjà enregistré des calques de même rang est gardé.
    r.app.save_scene(before.scene.clone()).unwrap();
    assert_eq!(serde_json::to_value(styled(&r, "Fin")).unwrap(), serde_json::to_value(before).unwrap());
}

#[tokio::test]
async fn l_image_du_plan_est_celle_du_moteur_de_diffusion() {
    use base64::Engine as _;
    let r = rig();
    let style = TextStyleDto { size: Some(64.0), font: Some("Archivo".into()), bold: Some(false), ..TextStyleDto::default() };
    let req = |w: f64| TextPreviewRequest {
        text: "Bienvenue à tous, installez-vous : le direct commence dans quelques minutes".into(),
        style: style.clone(),
        w,
        h: 0.2,
        theme: None,
    };
    let large = r.app.render_text(req(0.9)).unwrap();
    let etroit = r.app.render_text(req(0.3)).unwrap();
    // La taille ne change pas ; la largeur fixe les lignes ; la hauteur suit.
    assert_eq!((large.size, etroit.size), (64, 64));
    assert_eq!(large.width, (0.9f64 * 1920.0).round() as u32);
    assert!(etroit.lines > large.lines);
    assert_eq!(etroit.height, etroit.lines as u32 * etroit.line_height);
    // Le PNG décodé a la taille annoncée.
    let bytes = base64::engine::general_purpose::STANDARD.decode(&etroit.png).unwrap();
    let img = studio_chat_render::decode_png(&bytes).unwrap();
    assert_eq!((img.width, img.height), (etroit.width, etroit.height));
    // Même fonction, mêmes octets : le moteur de diffusion dessine avec les mêmes appels.
    let mut renderer = studio_chat_render::shared_text_renderer().lock().unwrap();
    let st = studio_core::text_style::TextStyle { size: Some(64), font: "Archivo".into(), bold: false, ..Default::default() };
    let frame = studio_engine::text::text_frame(studio_core::scene::Transform { x: 0.0, y: 0.0, w: 0.3, h: 0.2 }, (1920, 1080));
    let direct = studio_engine::text::render_text(
        &mut renderer,
        &studio_engine::text::TextDraw { text: "Bienvenue à tous, installez-vous : le direct commence dans quelques minutes", style: &st, color: [0xf2, 0xef, 0xe9], width: frame.width, canvas_height: 1080 },
    );
    assert_eq!(img.rgba, direct.image.rgba);
    assert_eq!(etroit.color, "#f2efe9");
}

#[tokio::test]
async fn l_apercu_resout_la_taille_absente_la_couleur_du_theme_et_borne_les_entrees() {
    let r = rig();
    let nue = r.app.render_text(TextPreviewRequest { text: "Titre".into(), style: TextStyleDto::default(), w: 0.8, h: 0.16, theme: Some("arcade".into()) }).unwrap();
    assert!((8..=173).contains(&nue.size), "{}", nue.size);
    assert_eq!(nue.color, "#ffffff", "couleur de texte du thème arcade");
    let propre = r.app.render_text(TextPreviewRequest { text: "Titre".into(), style: TextStyleDto { color: Some("#102030".into()), size: Some(50.0), ..TextStyleDto::default() }, w: 0.8, h: 0.1, theme: Some("arcade".into()) }).unwrap();
    assert_eq!(propre.color, "#102030");
    // Texte démesuré et largeur absurde : bornés, jamais de panique.
    let enorme = r.app.render_text(TextPreviewRequest { text: "é".repeat(5000), style: TextStyleDto { size: Some(f64::NAN), ..TextStyleDto::default() }, w: f64::INFINITY, h: -3.0, theme: None }).unwrap();
    assert!(enorme.width >= 1 && enorme.height >= 1 && enorme.width <= 1920);
}

#[tokio::test]
async fn les_polices_proposees_contiennent_archivo() {
    let r = rig();
    let f = r.app.list_fonts();
    assert!(f.iter().any(|n| n == "Archivo"));
    let mut sorted = f.clone();
    sorted.sort_by_key(|n| n.to_lowercase());
    assert_eq!(f, sorted);
}

#[tokio::test]
async fn les_scenes_sans_style_ne_changent_pas_de_forme_a_l_enregistrement() {
    let r = rig();
    // Une scène sans texte : aucune clé `styles` ni `style` n'apparaît.
    let json = serde_json::to_value(styled(&r, "Jeu")).unwrap();
    assert!(json.get("styles").is_none(), "{json}");
}
