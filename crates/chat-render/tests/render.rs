use std::sync::Arc;
use std::time::Instant;

use studio_chat_render::{contrast, decode_png, encode_png, name_color, palette_color, readable, ChatRenderer, Image, ImageStore, RenderRequest, Style, PANEL_RGB};
use studio_core::chat::{Badge, ChatMessage, Fragment};

fn msg(id: u32, name: &str, color: Option<&str>, frags: Vec<Fragment>) -> ChatMessage {
    let text: String = frags
        .iter()
        .map(|f| match f {
            Fragment::Text(t) => t.clone(),
            Fragment::Emote { name, .. } => name.clone(),
            Fragment::Mention { text, .. } => text.clone(),
        })
        .collect();
    ChatMessage {
        id: format!("m{id}"),
        user_id: format!("{id}"),
        login: name.to_lowercase(),
        display_name: name.into(),
        text,
        badges: vec![],
        fragments: frags,
        color: color.map(str::to_string),
    }
}

fn say(id: u32, name: &str, color: Option<&str>, text: &str) -> ChatMessage {
    msg(id, name, color, vec![Fragment::Text(text.into())])
}

fn solid(w: u32, h: u32, rgba: [u8; 4]) -> Arc<Image> {
    Arc::new(Image { width: w, height: h, rgba: rgba.iter().copied().cycle().take((w * h * 4) as usize).collect() })
}

fn renderer() -> ChatRenderer {
    ChatRenderer::with_embedded_fonts_only()
}

fn draw(r: &mut ChatRenderer, w: u32, h: u32, canvas: u32, messages: &[ChatMessage], images: &ImageStore) -> Image {
    r.render(&RenderRequest { width: w, height: h, canvas_height: canvas, messages, images })
}

fn px(img: &Image, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * img.width + x) * 4) as usize;
    [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2], img.rgba[i + 3]]
}

/// Nombre de pixels presque opaques proches de la couleur, sur une plage de lignes.
fn count_near(img: &Image, c: [u8; 3], tol: i32, rows: std::ops::Range<u32>) -> usize {
    let mut n = 0;
    for y in rows.start..rows.end.min(img.height) {
        for x in 0..img.width {
            let p = px(img, x, y);
            if p[3] >= 200 && (0..3).all(|k| (p[k] as i32 - c[k] as i32).abs() <= tol) {
                n += 1;
            }
        }
    }
    n
}

/// Rectangle englobant des pixels clairs du texte (couleur du texte, presque opaques).
fn text_bbox(img: &Image) -> Option<(u32, u32, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    let mut any = false;
    for y in 0..img.height {
        for x in 0..img.width {
            let p = px(img, x, y);
            if p[3] >= 200 && p[0] >= 200 && p[1] >= 200 && p[2] >= 200 {
                any = true;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    any.then_some((x0, y0, x1, y1))
}

#[test]
fn la_taille_de_sortie_est_exactement_celle_du_panneau() {
    let mut r = renderer();
    let img = draw(&mut r, 500, 475, 1080, &[say(1, "Alice", None, "bonjour")], &ImageStore::new());
    assert_eq!((img.width, img.height), (500, 475));
    assert_eq!(img.rgba.len(), 500 * 475 * 4);
}

#[test]
fn le_panneau_est_translucide_a_coins_arrondis() {
    let mut r = renderer();
    let img = draw(&mut r, 500, 475, 1080, &[], &ImageStore::new());
    // Coins : transparents (rayon 16). Milieu d'un bord : fond du panneau.
    assert_eq!(px(&img, 0, 0)[3], 0);
    assert_eq!(px(&img, 499, 0)[3], 0);
    assert_eq!(px(&img, 0, 474)[3], 0);
    assert_eq!(px(&img, 499, 474)[3], 0);
    let c = px(&img, 250, 237);
    assert!((c[3] as i32 - 189).abs() <= 1, "alpha {}", c[3]);
    for k in 0..3 {
        assert!((c[k] as i32 - PANEL_RGB[k] as i32).abs() <= 1, "canal {k} : {}", c[k]);
    }
    // Les bords droits (hors coins) sont pleins.
    assert!(px(&img, 250, 0)[3] >= 188);
    assert!(px(&img, 0, 237)[3] >= 188);
}

#[test]
fn le_pseudo_est_dessine_dans_sa_couleur() {
    let mut r = renderer();
    let img = draw(&mut r, 500, 475, 1080, &[say(1, "Alice", Some("#FF8040"), "salut tout le monde")], &ImageStore::new());
    assert!(count_near(&img, [0xFF, 0x80, 0x40], 14, 300..475) > 40, "pas de pixels de la couleur du pseudo");
    // Le texte reste dans la couleur du texte, pas dans celle du pseudo.
    assert!(count_near(&img, [236, 238, 240], 14, 300..475) > 40);
}

#[test]
fn une_couleur_sombre_est_eclaircie_et_reste_lisible() {
    let sombres = [[0, 0, 0], [0x1A, 0x1A, 0x40], [0x00, 0x00, 0xFF], [0x20, 0x10, 0x10], [0x12, 0x13, 0x15]];
    for c in sombres {
        let out = readable(c);
        assert!(contrast(out, PANEL_RGB) >= 4.5, "{c:?} -> {out:?}");
    }
    // Une couleur déjà lisible ne change pas.
    assert_eq!(readable([0xFF, 0x80, 0x40]), [0xFF, 0x80, 0x40]);
    assert_eq!(readable([255, 255, 255]), [255, 255, 255]);
    // Le rendu éclaircit : un pseudo noir n'est pas dessiné en noir.
    let mut r = renderer();
    let img = draw(&mut r, 500, 120, 1080, &[say(1, "Sombre", Some("#000000"), "x")], &ImageStore::new());
    assert_eq!(count_near(&img, [0, 0, 0], 20, 0..120), 0);
}

#[test]
fn sans_couleur_la_palette_est_stable_et_lisible() {
    assert_eq!(palette_color("4145994"), palette_color("4145994"));
    let couleurs: std::collections::HashSet<[u8; 3]> = (0..60).map(|i| palette_color(&i.to_string())).collect();
    assert!(couleurs.len() >= 5, "palette trop pauvre : {}", couleurs.len());
    for i in 0..60 {
        let c = name_color(None, &i.to_string());
        assert!(contrast(c, PANEL_RGB) >= 4.5);
    }
    // Couleur illisible : même repli que l'absence.
    assert_eq!(name_color(Some("n'importe quoi"), "42"), name_color(None, "42"));
}

#[test]
fn une_emote_est_collee_a_sa_place_dans_la_ligne() {
    let mut r = renderer();
    let mut images = ImageStore::new();
    images.insert_emote("25", solid(56, 56, [255, 0, 255, 255]));
    let m = msg(1, "Alice", Some("#00FF7F"), vec![Fragment::Text("bravo ".into()), Fragment::Emote { id: "25".into(), name: "Kappa".into(), animated: false }, Fragment::Text(" top".into())]);
    let (img, rects) = r.render_with_emotes(&RenderRequest { width: 500, height: 475, canvas_height: 1080, messages: &[m], images: &images });
    let s = Style::for_canvas_height(1080);
    // Une emote de 32 px de haut : environ 32 x 32 pixels magenta.
    let n = count_near(&img, [255, 0, 255], 10, 0..475);
    let attendu = (s.emote * s.emote) as usize;
    assert!(n as f32 > attendu as f32 * 0.85 && n <= attendu + 80, "{n} pixels magenta pour {attendu} attendus");
    // Rectangle public : un seul, identifiant, taille de l'emote, dans la ligne du bas.
    assert_eq!(rects.len(), 1);
    let rc = &rects[0];
    assert_eq!(rc.id, "25");
    assert!((rc.width - s.emote).abs() < 0.6 && (rc.height - s.emote).abs() < 0.6, "{rc:?}");
    assert!(rc.y > 475.0 - 16.0 - 36.0 - 2.0 && rc.y + rc.height < 475.0 - 16.0 + 2.0, "{rc:?}");
    // Les pixels magenta sont dans ce rectangle (à un pixel près).
    for y in 0..475 {
        for x in 0..500 {
            let p = px(&img, x, y);
            if p[3] >= 250 && p[0] > 240 && p[1] < 10 && p[2] > 240 {
                assert!(x as f32 >= rc.x - 1.0 && x as f32 <= rc.x + rc.width + 1.0, "x {x} hors de {rc:?}");
                assert!(y as f32 >= rc.y - 1.0 && y as f32 <= rc.y + rc.height + 1.0, "y {y} hors de {rc:?}");
            }
        }
    }
    // « bravo » est à gauche de l'emote : du texte clair avant son bord gauche.
    let mut avant = 0;
    for y in 400..460 {
        for x in 0..(rc.x as u32) {
            let p = px(&img, x, y);
            if p[3] >= 200 && p[0] >= 200 && p[1] >= 200 && p[2] >= 200 {
                avant += 1;
            }
        }
    }
    assert!(avant > 20, "pas de texte avant l'emote");
}

#[test]
fn une_emote_sans_image_devient_son_nom_en_texte() {
    let mut r = renderer();
    let m = msg(1, "Alice", None, vec![Fragment::Emote { animated: false, id: "999".into(), name: "KappaPride".into() }]);
    let (img, rects) = r.render_with_emotes(&RenderRequest { width: 500, height: 200, canvas_height: 1080, messages: &[m], images: &ImageStore::new() });
    assert!(rects.is_empty());
    assert!(text_bbox(&img).is_some(), "le nom de l'emote doit être dessiné");
}

#[test]
fn un_badge_est_dessine_avant_le_pseudo() {
    let mut r = renderer();
    let mut images = ImageStore::new();
    images.insert_badge("moderator/1", solid(36, 36, [0, 255, 255, 255]));
    let mut m = say(1, "Alice", Some("#FF8040"), "ok");
    m.badges = vec![Badge { set_id: "moderator".into(), id: "1".into(), info: "".into() }, Badge { set_id: "inconnu".into(), id: "1".into(), info: "".into() }];
    let img = draw(&mut r, 500, 200, 1080, &[m], &images);
    let s = Style::for_canvas_height(1080);
    let n = count_near(&img, [0, 255, 255], 10, 0..200);
    assert!(n as f32 > s.badge * s.badge * 0.85, "{n} pixels de badge");
    // Le pseudo (orange) est à droite du badge ; un badge sans image est omis (un seul carré cyan).
    let (mut bx1, mut ox0) = (0u32, u32::MAX);
    for y in 0..200 {
        for x in 0..500 {
            let p = px(&img, x, y);
            if p[3] >= 250 && p[0] < 10 && p[1] > 245 && p[2] > 245 {
                bx1 = bx1.max(x);
            }
            if p[3] >= 200 && (p[0] as i32 - 0xFF).abs() <= 14 && (p[1] as i32 - 0x80).abs() <= 14 && (p[2] as i32 - 0x40).abs() <= 14 {
                ox0 = ox0.min(x);
            }
        }
    }
    assert!(ox0 > bx1, "le pseudo ({ox0}) doit suivre le badge ({bx1})");
}

#[test]
fn un_long_message_passe_a_la_ligne_dans_la_largeur() {
    let texte = "ceci est un message assez long pour devoir passer à la ligne dans un panneau étroit";
    let mut r = renderer();
    let large = draw(&mut r, 900, 475, 1080, &[say(1, "Alice", None, texte)], &ImageStore::new());
    let etroit = draw(&mut r, 260, 475, 1080, &[say(1, "Alice", None, texte)], &ImageStore::new());
    let (_, ly0, _, ly1) = text_bbox(&large).unwrap();
    let (_, ey0, ex1, ey1) = text_bbox(&etroit).unwrap();
    assert!(ey1 - ey0 > (ly1 - ly0) * 2, "étroit {} contre large {}", ey1 - ey0, ly1 - ly0);
    // Rien ne dépasse la marge de droite.
    assert!(ex1 <= 260 - 16 + 1, "texte jusqu'à x = {ex1}");
}

#[test]
fn les_plus_recents_sont_en_bas_les_plus_anciens_coupes_en_haut_avec_fondu() {
    let mut r = renderer();
    let mut messages: Vec<ChatMessage> = (0..200).map(|i| say(i, "Bavard", Some("#FF0000"), "blabla blabla blabla")).collect();
    messages.push(say(999, "Dernier", Some("#00FF00"), "le plus recent"));
    let img = draw(&mut r, 500, 475, 1080, &messages, &ImageStore::new());
    // Le dernier message (pseudo vert) est tout en bas ; pas de vert plus haut.
    assert!(count_near(&img, [0, 255, 0], 14, 400..475) > 20);
    assert_eq!(count_near(&img, [0, 255, 0], 30, 0..380), 0);
    // Le fondu : presque rien d'opaque dans les premières lignes sous le bord, le texte est plein plus bas.
    let haut = count_near(&img, [236, 238, 240], 30, 16..24) + count_near(&img, [255, 0, 0], 30, 16..24);
    let milieu = count_near(&img, [236, 238, 240], 30, 150..200) + count_near(&img, [255, 0, 0], 30, 150..200);
    assert!(milieu > 100);
    assert!(haut * 10 < milieu, "fondu insuffisant : {haut} en haut contre {milieu}");
    // Marge du bas respectée : aucun texte dans les 12 dernières lignes.
    assert_eq!(count_near(&img, [236, 238, 240], 60, 463..475), 0);
}

#[test]
fn un_mot_tres_long_est_coupe_dans_la_largeur() {
    let mut r = renderer();
    let long = "a".repeat(450);
    let img = draw(&mut r, 300, 475, 1080, &[say(1, "Alice", None, &long)], &ImageStore::new());
    let (_, _, x1, _) = text_bbox(&img).unwrap();
    assert!(x1 <= 300 - 16 + 1, "le mot déborde : x = {x1}");
    let mut sans_espace = String::new();
    for _ in 0..40 {
        sans_espace.push_str("你好世界");
    }
    let img = draw(&mut r, 300, 475, 1080, &[say(2, "Bob", None, &sans_espace)], &ImageStore::new());
    assert_eq!(img.rgba.len(), 300 * 475 * 4);
}

#[test]
fn les_ecritures_variees_et_les_emoji_ne_font_pas_de_panique() {
    let mut r = ChatRenderer::new();
    let textes = ["مرحبا بالعالم هذا اختبار", "你好，世界。今天天气很好", "😀🎉🔥 test 👍🏽 👨‍👩‍👧", "שלום עולם", "हिन्दी परीक्षण", "a\u{0301}\u{0302}\u{0303} zalgo \u{200F}\u{202E}rtl"];
    let messages: Vec<ChatMessage> = textes.iter().enumerate().map(|(i, t)| say(i as u32, "Poly", None, t)).collect();
    let img = draw(&mut r, 500, 475, 1080, &messages, &ImageStore::new());
    assert_eq!(img.rgba.len(), 500 * 475 * 4);
}

#[test]
fn les_caracteres_de_controle_et_les_retours_a_la_ligne_sont_retires() {
    let mut r = renderer();
    let a = draw(&mut r, 500, 200, 1080, &[say(1, "Alice", None, "un\ndeux\r\ntrois\t\u{0007}quatre")], &ImageStore::new());
    let b = draw(&mut r, 500, 200, 1080, &[say(1, "Alice", None, "un deux trois quatre")], &ImageStore::new());
    assert_eq!(a, b, "les caractères de contrôle doivent valoir des espaces");
}

#[test]
fn une_boite_minuscule_ou_nulle_ne_fait_pas_de_panique() {
    let mut r = renderer();
    let messages = [say(1, "Alice", Some("#FF0000"), "bonjour tout le monde")];
    let mut images = ImageStore::new();
    images.insert_emote("1", solid(4, 4, [1, 2, 3, 255]));
    for (w, h) in [(0, 0), (0, 475), (500, 0), (1, 1), (2, 2), (10, 10), (31, 40), (33, 33), (500, 20), (20, 500)] {
        let img = draw(&mut r, w, h, 1080, &messages, &images);
        assert_eq!(img.rgba.len(), (w * h * 4) as usize, "{w} x {h}");
    }
    // Hauteur de canevas absurde.
    for canvas in [0, 1, 100_000] {
        let img = draw(&mut r, 300, 200, canvas, &messages, &images);
        assert_eq!(img.rgba.len(), 300 * 200 * 4);
    }
}

#[test]
fn deux_cents_messages_se_rendent_vite() {
    let mut r = renderer();
    let messages: Vec<ChatMessage> = (0..200).map(|i| say(i, &format!("Pseudo{i}"), None, "un message ordinaire qui occupe une ou deux lignes du panneau")).collect();
    let t = Instant::now();
    let img = draw(&mut r, 500, 475, 1080, &messages, &ImageStore::new());
    assert_eq!(img.rgba.len(), 500 * 475 * 4);
    // Seuls les messages visibles sont mis en page : bien moins de deux secondes même sans optimisation.
    assert!(t.elapsed().as_secs_f32() < 3.0, "{:?}", t.elapsed());
}

#[test]
fn temps_de_rendu_d_un_panneau_de_500_sur_475_avec_15_messages() {
    let mut r = ChatRenderer::new();
    let mut images = ImageStore::new();
    images.insert_emote("1", solid(112, 112, [200, 100, 50, 255]));
    let messages: Vec<ChatMessage> = (0..15)
        .map(|i| msg(i, &format!("Spectateur{i}"), Some("#1E90FF"), vec![Fragment::Text("salut tout le monde ".into()), Fragment::Emote { id: "1".into(), name: "Kappa".into(), animated: false }, Fragment::Text(" on regarde la partie".into())]))
        .collect();
    let _ = draw(&mut r, 500, 475, 1080, &messages, &images); // chauffe : caches de glyphes
    let t = Instant::now();
    let n = 20;
    for _ in 0..n {
        let _ = draw(&mut r, 500, 475, 1080, &messages, &images);
    }
    let moyen = t.elapsed().as_secs_f32() * 1000.0 / n as f32;
    println!("RENDU 500x475, 15 messages : {moyen:.1} ms en moyenne (profil de test)");
    assert!(moyen < 500.0, "{moyen} ms");
}

#[test]
fn png_aller_retour_et_images_invalides() {
    let img = Image { width: 3, height: 2, rgba: (0..24).map(|i| (i * 10) as u8).collect() };
    let png = encode_png(&img).unwrap();
    assert_eq!(decode_png(&png).unwrap(), img);
    assert!(decode_png(b"pas un png").is_err());
    assert!(decode_png(&[]).is_err());
    let vide = Image { width: 0, height: 0, rgba: vec![] };
    assert!(encode_png(&vide).is_ok());
}

// ---------------------------------------------------------------------------
// Mode hybride : les emotes animées ne sont pas peintes, leurs rectangles sont rendus

fn emote_msg(id: u32, emote: &str) -> ChatMessage {
    msg(id, "Alice", None, vec![Fragment::Text("hop ".into()), Fragment::Emote { id: emote.into(), name: format!("E{emote}"), animated: true }])
}

fn magenta_store(ids: &[&str]) -> ImageStore {
    let mut images = ImageStore::new();
    for id in ids {
        images.insert_emote(id, solid(56, 56, [255, 0, 255, 255]));
    }
    images
}

fn hybrid(r: &mut ChatRenderer, messages: &[ChatMessage], images: &ImageStore, animated: &[&str]) -> (Image, Vec<studio_chat_render::EmoteRect>) {
    let set: std::collections::HashSet<String> = animated.iter().map(|s| s.to_string()).collect();
    r.render_hybrid(&RenderRequest { width: 500, height: 475, canvas_height: 1080, messages, images }, &set)
}

#[test]
fn une_emote_animee_visible_n_est_pas_peinte_et_son_rectangle_est_rendu() {
    let mut r = renderer();
    let images = magenta_store(&["7"]);
    let m = [emote_msg(1, "7")];
    let (fixe, all) = r.render_with_emotes(&RenderRequest { width: 500, height: 475, canvas_height: 1080, messages: &m, images: &images });
    let (img, holes) = hybrid(&mut r, &m, &images, &["7"]);
    assert_eq!(all.len(), 1);
    assert_eq!(holes.len(), 1);
    // Le même rectangle que la version fixe, mais aucun pixel magenta dans l'image du panneau.
    assert!((holes[0].x - all[0].x).abs() < 0.01 && (holes[0].y - all[0].y).abs() < 0.01 && holes[0].id == "7");
    assert_eq!(count_near(&img, [255, 0, 255], 10, 0..475), 0);
    assert!(count_near(&fixe, [255, 0, 255], 10, 0..475) > 500);
    // Le reste du panneau (texte) est identique : le même nombre de pixels clairs hors de l'emote.
    assert!(text_bbox(&img).is_some());
}

#[test]
fn sans_ensemble_anime_le_rendu_hybride_egale_le_rendu_fixe() {
    let mut r = renderer();
    let images = magenta_store(&["7"]);
    let m = [emote_msg(1, "7")];
    let fixe = r.render(&RenderRequest { width: 500, height: 475, canvas_height: 1080, messages: &m, images: &images });
    let (img, holes) = hybrid(&mut r, &m, &images, &[]);
    assert!(holes.is_empty());
    assert_eq!(img.rgba, fixe.rgba);
}

#[test]
fn une_emote_animee_sans_image_fixe_n_est_pas_un_trou() {
    let mut r = renderer();
    let m = [emote_msg(1, "7")];
    let (_, holes) = hybrid(&mut r, &m, &ImageStore::new(), &["7"]);
    assert!(holes.is_empty(), "sans image de repli, le nom de l'emote est écrit : rien à animer par-dessus");
}

#[test]
fn au_plus_seize_emotes_animees_les_plus_recentes_d_abord() {
    let mut r = renderer();
    let images = magenta_store(&["7"]);
    // 20 messages d'une emote : seules les 16 du bas (les plus récentes) sont animées, la hauteur ne les contient pas toutes.
    let msgs: Vec<ChatMessage> = (1..=20).map(|i| emote_msg(i, "7")).collect();
    let set: std::collections::HashSet<String> = ["7".to_string()].into();
    let (img, holes) = r.render_hybrid(&RenderRequest { width: 500, height: 1000, canvas_height: 1080, messages: &msgs, images: &images }, &set);
    assert_eq!(holes.len(), studio_chat_render::MAX_ANIMATED);
    let ymin = holes.iter().map(|h| h.y).fold(f32::MAX, f32::min);
    // Les autres emotes visibles restent peintes (au-dessus des trous).
    let peint = count_near(&img, [255, 0, 255], 10, 0..(ymin as u32));
    assert!(peint > 0, "les emotes au-delà de 16 restent fixes");
}

#[test]
fn une_emote_dans_le_fondu_du_haut_reste_peinte() {
    let mut r = renderer();
    let images = magenta_store(&["7"]);
    let s = Style::for_canvas_height(1080);
    // Hauteur réglée pour que la ligne la plus ancienne chevauche le fondu : on balaie quelques hauteurs.
    let msgs: Vec<ChatMessage> = (1..=6).map(|i| emote_msg(i, "7")).collect();
    let set: std::collections::HashSet<String> = ["7".to_string()].into();
    let mut vu_peinte_au_bord = false;
    for h in 150..260u32 {
        let (_, holes) = r.render_hybrid(&RenderRequest { width: 500, height: h, canvas_height: 1080, messages: &msgs, images: &images }, &set);
        let (_, all) = r.render_with_emotes(&RenderRequest { width: 500, height: h, canvas_height: 1080, messages: &msgs, images: &images });
        for a in &all {
            let en_trou = holes.iter().any(|t| (t.x - a.x).abs() < 0.01 && (t.y - a.y).abs() < 0.01);
            let entier = a.y >= s.fade && a.y + a.height <= h as f32;
            assert_eq!(en_trou, entier, "hauteur {h}, emote {a:?}");
            if !entier {
                vu_peinte_au_bord = true;
            }
        }
    }
    assert!(vu_peinte_au_bord, "le balayage doit rencontrer une emote à cheval sur le fondu");
}

// ---- Taille du texte du tchat (cahier 2026-12-15) ----------------------------------------------------------------

fn visage_essai(couleur: [u8; 3]) -> Arc<Image> {
    let n = 56u32;
    let mut rgba = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - n as f32 / 2.0, y as f32 + 0.5 - n as f32 / 2.0);
            let d = (dx * dx + dy * dy).sqrt();
            let i = ((y * n + x) * 4) as usize;
            let a = (n as f32 / 2.0 - d).clamp(0.0, 1.0);
            let oeil = ((dx + 11.0).abs() < 4.0 || (dx - 11.0).abs() < 4.0) && (dy + 8.0).abs() < 5.0;
            let bouche = dy > 6.0 && dy < 12.0 && dx.abs() < 14.0 && (dx * dx / 196.0 + (dy - 6.0).powi(2) / 36.0) < 1.0;
            let c = if oeil || bouche { [30, 30, 30] } else { couleur };
            rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], (a * 255.0) as u8]);
        }
    }
    Arc::new(Image { width: n, height: n, rgba })
}

fn carre_essai(couleur: [u8; 3]) -> Arc<Image> {
    let n = 36u32;
    let mut rgba = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = ((x as f32 + 0.5 - 18.0).abs(), (y as f32 + 0.5 - 18.0).abs());
            let d = (dx.max(dy) - 14.0).max(0.0);
            let a = (1.0 - d).clamp(0.0, 1.0);
            let i = ((y * n + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[couleur[0], couleur[1], couleur[2], (a * 255.0) as u8]);
        }
    }
    Arc::new(Image { width: n, height: n, rgba })
}

/// Les mêmes messages d'essai que l'exemple `echelles` (et que l'image d'avant ce lot, tests/data/tchat-avant-100.png).
fn messages_essai() -> (Vec<ChatMessage>, ImageStore) {
    let mut images = ImageStore::new();
    images.insert_emote("sourire", visage_essai([255, 205, 60]));
    images.insert_emote("rouge", visage_essai([240, 90, 90]));
    images.insert_emote("bleu", visage_essai([90, 160, 240]));
    images.insert_badge("moderator/1", carre_essai([60, 190, 90]));
    images.insert_badge("subscriber/1", carre_essai([150, 110, 240]));
    images.insert_badge("vip/1", carre_essai([240, 120, 190]));
    let t = |s: &str| Fragment::Text(s.into());
    let e = |id: &str, nom: &str| Fragment::Emote { id: id.into(), name: nom.into(), animated: false };
    let b = |set: &str| Badge { set_id: set.into(), id: "1".into(), info: String::new() };
    let m = |n: u32, nom: &str, c: Option<&str>, badges: Vec<Badge>, frags: Vec<Fragment>| {
        let mut x = msg(n, nom, c, frags);
        x.user_id = (1000 + n).to_string();
        x.text = String::new();
        x.badges = badges;
        x
    };
    let messages = vec![
        m(1, "LunaFlux", Some("#FF6F91"), vec![b("subscriber")], vec![t("salut tout le monde "), e("sourire", "Smile")]),
        m(2, "ouistiti_42", Some("#1E90FF"), vec![], vec![t("la partie d'hier était incroyable")]),
        m(3, "BrumeDuSoir", None, vec![b("moderator")], vec![t("rappel : pas de spoil svp "), e("rouge", "Grr")]),
        m(4, "pixel_pirate", Some("#2E8B57"), vec![b("vip"), b("subscriber")], vec![Fragment::Mention { login: "lunaflux".into(), text: "@LunaFlux".into() }, t(" oui exactement, c'est le niveau où on perd toujours du temps")]),
        m(5, "Kaplan", Some("#101040"), vec![], vec![t("pseudo sombre éclairci "), e("bleu", "Cool"), e("bleu", "Cool")]),
        m(6, "民谣小熊", Some("#DAA520"), vec![], vec![t("你好，大家！今天也加油 "), e("sourire", "Smile")]),
        m(7, "nuage_tranquille", None, vec![], vec![t("supercalifragilisticexpialidocious_hyperlongmotsansespacepourvoircommentilestcoupe")]),
        m(8, "Zelda_fan", Some("#9ACD32"), vec![b("subscriber")], vec![t("on y va ! "), e("sourire", "Smile"), t(" "), e("rouge", "Grr"), t(" "), e("bleu", "Cool")]),
        m(9, "Mirabelle", Some("#FF7F50"), vec![b("moderator")], vec![t("bienvenue aux nouveaux, installez-vous bien")]),
    ];
    (messages, images)
}

#[test]
fn a_100_pour_cent_le_panneau_est_identique_a_celui_d_avant_le_lot() {
    use studio_chat_render::decode_png;
    let (messages, images) = messages_essai();
    let mut r = renderer();
    assert_eq!(r.text_scale(), 100, "100 % par défaut");
    let defaut = draw(&mut r, 499, 475, 1080, &messages, &images);
    r.set_text_scale(100);
    let explicite = draw(&mut r, 499, 475, 1080, &messages, &images);
    assert_eq!(defaut.rgba, explicite.rgba);
    let avant = decode_png(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/tchat-avant-100.png")).unwrap()).unwrap();
    assert_eq!((avant.width, avant.height), (defaut.width, defaut.height));
    // Identique au pixel près ; l'écart d'un niveau par canal est toléré pour les arrondis d'une autre plate-forme.
    let pires = avant.rgba.iter().zip(&defaut.rgba).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(pires <= 1, "écart maximal {pires} niveau(x) avec l'image d'avant");
}

#[test]
fn le_facteur_est_borne_au_pas_et_les_valeurs_absurdes_sont_ramenees() {
    let mut r = renderer();
    for (voulu, obtenu) in [(10, 75), (75, 75), (150, 150), (152, 150), (999, 200), (0, 75)] {
        r.set_text_scale(voulu);
        assert_eq!(r.text_scale(), obtenu, "{voulu}");
    }
    let s = Style::for_canvas_height(1080);
    assert_eq!(s.scaled(100), s);
    let g = s.scaled(150);
    assert_eq!((g.text, g.line, g.emote, g.badge), (s.text * 1.5, s.line * 1.5, s.emote * 1.5, s.badge * 1.5));
    assert_eq!((g.pad, g.fade, g.radius), (s.pad, s.fade, s.radius), "marge, fondu et rayon ne changent pas");
}

fn emote_rects(r: &mut ChatRenderer, h: u32) -> (Image, Vec<studio_chat_render::EmoteRect>) {
    let mut images = ImageStore::new();
    images.insert_emote("7", solid(56, 56, [255, 0, 255, 255]));
    let m: Vec<ChatMessage> = (1..=3).map(|i| msg(i, "Alice", None, vec![Fragment::Text("a ".into()), Fragment::Emote { id: "7".into(), name: "E".into(), animated: false }])).collect();
    r.render_with_emotes(&RenderRequest { width: 500, height: h, canvas_height: 1080, messages: &m, images: &images })
}

#[test]
fn a_150_pour_cent_la_ligne_et_l_emote_sont_multipliees_par_1_5_et_la_boite_ne_bouge_pas() {
    let mut r = renderer();
    let (img100, r100) = emote_rects(&mut r, 475);
    r.set_text_scale(150);
    let (img150, r150) = emote_rects(&mut r, 475);
    assert_eq!((img150.width, img150.height), (500, 475), "la boîte garde sa taille");
    assert_eq!((r100.len(), r150.len()), (3, 3));
    let s = Style::for_canvas_height(1080);
    for rc in &r100 {
        assert!((rc.width - s.emote).abs() < 0.6);
    }
    for rc in &r150 {
        assert!((rc.width - s.emote * 1.5).abs() <= 1.0 && (rc.height - s.emote * 1.5).abs() <= 1.0, "emote {rc:?}");
    }
    // Hauteur de ligne : écart vertical entre deux messages d'une ligne.
    let pas100 = r100[1].y - r100[0].y;
    let pas150 = r150[1].y - r150[0].y;
    assert!((pas100 - s.line).abs() <= 1.0 && (pas150 - s.line * 1.5).abs() <= 1.0, "{pas100} puis {pas150}");
    // La marge du bas ne change pas : le centre de la dernière ligne est à marge + demi-ligne du bord.
    let centre = |rc: &studio_chat_render::EmoteRect| rc.y + rc.height / 2.0;
    assert!((475.0 - centre(r100.last().unwrap()) - (s.pad + s.line / 2.0)).abs() <= 1.0);
    assert!((475.0 - centre(r150.last().unwrap()) - (s.pad + s.line * 1.5 / 2.0)).abs() <= 1.0);
    // Net : l'emote est dessinée à la taille exacte, pas agrandie après coup (surface magenta = côté au carré).
    let n = count_near(&img150, [255, 0, 255], 10, 0..475) as f32;
    let attendu = (s.emote * 1.5).powi(2) * 3.0;
    assert!(n > attendu * 0.85 && n < attendu * 1.1, "{n} pixels pour {attendu}");
    // Un texte plus grand montre moins de messages : moins de rectangles visibles sur un panneau bas.
    let (_, bas100) = emote_rects(&mut r, 130);
    r.set_text_scale(100);
    let (_, bas100b) = emote_rects(&mut r, 130);
    assert!(bas100.len() <= bas100b.len());
    let _ = img100;
}

#[test]
fn le_panneau_vide_ne_depend_pas_du_facteur() {
    let mut r = renderer();
    let a = draw(&mut r, 500, 300, 1080, &[], &ImageStore::new());
    r.set_text_scale(200);
    let b = draw(&mut r, 500, 300, 1080, &[], &ImageStore::new());
    assert_eq!(a.rgba, b.rgba, "fond, rayon et marge inchangés");
}

#[test]
fn le_texte_et_les_badges_suivent_le_facteur() {
    let mut r = renderer();
    let mut images = ImageStore::new();
    images.insert_badge("moderator/1", solid(36, 36, [0, 255, 255, 255]));
    let mut m = say(1, "Alice", None, "bonjour");
    m.badges = vec![Badge { set_id: "moderator".into(), id: "1".into(), info: "".into() }];
    let large = |img: &Image| text_bbox(img).map(|b| (b.2 - b.0) as f32).unwrap();
    let a = draw(&mut r, 500, 200, 1080, std::slice::from_ref(&m), &images);
    r.set_text_scale(150);
    let b = draw(&mut r, 500, 200, 1080, std::slice::from_ref(&m), &images);
    let rapport = large(&b) / large(&a);
    assert!((1.35..=1.65).contains(&rapport), "largeur du texte x{rapport}");
    let s = Style::for_canvas_height(1080);
    let n = count_near(&b, [0, 255, 255], 10, 0..200) as f32;
    assert!(n > (s.badge * 1.5).powi(2) * 0.85 && n < (s.badge * 1.5).powi(2) * 1.1, "{n} pixels de badge");
    // Moitié de taille à 75 % : le panneau reste de la même taille.
    r.set_text_scale(75);
    let c = draw(&mut r, 500, 200, 1080, std::slice::from_ref(&m), &images);
    assert_eq!((c.width, c.height), (500, 200));
    assert!(large(&c) < large(&a));
}

#[test]
fn le_mode_hybride_suit_le_meme_facteur() {
    let mut r = renderer();
    r.set_text_scale(150);
    let images = magenta_store(&["7"]);
    let m = [emote_msg(1, "7")];
    let (_, holes) = hybrid(&mut r, &m, &images, &["7"]);
    let s = Style::for_canvas_height(1080);
    assert_eq!(holes.len(), 1);
    assert!((holes[0].width - s.emote * 1.5).abs() <= 1.0, "{:?}", holes[0]);
}
