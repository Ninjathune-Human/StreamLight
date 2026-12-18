//! Mise en page et dessin des calques Texte et Compte à rebours. Polices de test : Archivo, embarquée.

use studio_chat_render::{Image, TextRenderer, TextRequest, LINE_HEIGHT_RATIO};
use studio_core::text_style::{TextAlign, TextStyle};

const PHRASE: &str = "un deux trois quatre cinq six sept huit neuf dix onze douze";

fn renderer() -> TextRenderer {
    TextRenderer::with_embedded_fonts_only()
}

fn style(size: u32) -> TextStyle {
    TextStyle { size: Some(size), font: "Archivo".into(), bold: false, ..TextStyle::default() }
}

fn req<'a>(text: &'a str, style: &'a TextStyle, width: u32) -> TextRequest<'a> {
    TextRequest { text, style, width, canvas_height: 1080, color: [255, 255, 255] }
}

fn alpha(img: &Image, x: u32, y: u32) -> u8 {
    img.rgba[((y * img.width + x) * 4 + 3) as usize]
}

/// Colonnes extrêmes (première, dernière) portant de l'encre, si le dessin n'est pas vide.
fn ink_columns(img: &Image) -> Option<(u32, u32)> {
    let cols: Vec<u32> = (0..img.width).filter(|&x| (0..img.height).any(|y| alpha(img, x, y) > 40)).collect();
    Some((*cols.first()?, *cols.last()?))
}

/// Dernière ligne portant de l'encre.
fn last_ink_row(img: &Image) -> Option<u32> {
    (0..img.height).rev().find(|&y| (0..img.width).any(|x| alpha(img, x, y) > 40))
}

fn ink(img: &Image) -> usize {
    img.rgba.chunks_exact(4).filter(|p| p[3] > 40).count()
}

#[test]
fn la_largeur_du_cadre_fixe_les_lignes_sans_changer_la_taille() {
    let mut r = renderer();
    let s = style(48);
    let large = r.layout(&req(PHRASE, &s, 2000));
    let moyen = r.layout(&req(PHRASE, &s, 700));
    let etroit = r.layout(&req(PHRASE, &s, 300));
    assert_eq!(large.lines, 1);
    assert!(moyen.lines >= 2 && moyen.lines < etroit.lines, "{} puis {}", moyen.lines, etroit.lines);
    // La taille des caractères ne change jamais.
    assert_eq!(large.font_px, 48.0);
    assert_eq!(moyen.font_px, 48.0);
    assert_eq!(etroit.font_px, 48.0);
    assert_eq!(large.line_height, etroit.line_height);
}

#[test]
fn la_hauteur_suit_le_nombre_de_lignes_fois_la_hauteur_de_ligne() {
    let mut r = renderer();
    let s = style(40);
    for width in [250, 500, 1500] {
        let l = r.layout(&req(PHRASE, &s, width));
        assert_eq!(l.height, l.lines as u32 * l.line_height, "largeur {width}");
        let img = r.render(&req(PHRASE, &s, width));
        assert_eq!((img.image.width, img.image.height), (width, l.height));
        assert_eq!(img.layout, l);
    }
}

#[test]
fn un_mot_trop_long_est_coupe_a_la_lettre_et_rien_ne_depasse() {
    let mut r = renderer();
    let s = style(60);
    let mot = "Anticonstitutionnellement";
    let l = r.layout(&req(mot, &s, 200));
    assert!(l.lines >= 2, "{} lignes", l.lines);
    let img = r.render(&req(mot, &s, 200)).image;
    assert!(ink_columns(&img).is_some());
    // Le dessin n'est jamais plus large que le cadre ni plus haut que les lignes comptées.
    assert_eq!(img.width, 200);
    assert_eq!(img.height, l.height);
}

#[test]
fn les_retours_a_la_ligne_saisis_sont_respectes() {
    let mut r = renderer();
    let s = style(40);
    assert_eq!(r.layout(&req("a\nb\nc", &s, 1500)).lines, 3);
    assert_eq!(r.layout(&req("a\n\nb", &s, 1500)).lines, 3);
    assert_eq!(r.layout(&req("a\r\nb", &s, 1500)).lines, 2);
    assert_eq!(r.layout(&req("", &s, 1500)).lines, 1, "un texte vide garde une ligne");
}

#[test]
fn les_alignements_placent_le_texte_dans_le_cadre() {
    let mut r = renderer();
    let w = 900;
    let mut cols = |align| {
        let s = TextStyle { align, ..style(48) };
        ink_columns(&r.render(&req("Bonjour", &s, w)).image).expect("encre")
    };
    let (gl, gr) = cols(TextAlign::Left);
    let (cl, cr) = cols(TextAlign::Center);
    let (rl, rr) = cols(TextAlign::Right);
    assert!(gl <= 6, "gauche : {gl}");
    assert!(gr < w / 2);
    let (marge_g, marge_d) = (cl as i32, (w - 1 - cr) as i32);
    assert!((marge_g - marge_d).abs() <= 4, "centre : {marge_g} contre {marge_d}");
    assert!(w - 1 - rr <= 6, "droite : {rr}");
    assert!(rl > w / 2);
}

#[test]
fn la_couleur_est_celle_demandee() {
    let mut r = renderer();
    let s = style(48);
    let img = r.render(&TextRequest { color: [200, 40, 10], ..req("Rouge", &s, 600) }).image;
    let mut n = 0;
    for p in img.rgba.chunks_exact(4).filter(|p| p[3] >= 128) {
        // Les pixels translucides ont subi l'arrondi de la prémultiplication (les très transparents sont ignorés).
        let tol = if p[3] == 255 { 0 } else { 3 };
        for (got, want) in [p[0], p[1], p[2]].into_iter().zip([200u8, 40, 10]) {
            assert!(got.abs_diff(want) <= tol, "alpha {} : {got} contre {want}", p[3]);
        }
        n += 1;
    }
    assert!(n > 100);
}

#[test]
fn gras_italique_et_souligne_changent_le_dessin() {
    let mut r = renderer();
    let base = r.render(&req("Titre", &style(64), 800)).image;
    let gras = r.render(&req("Titre", &TextStyle { bold: true, ..style(64) }, 800)).image;
    let ital = r.render(&req("Titre", &TextStyle { italic: true, ..style(64) }, 800)).image;
    let sous = r.render(&req("Titre", &TextStyle { underline: true, ..style(64) }, 800)).image;
    assert_ne!(base.rgba, gras.rgba, "gras");
    assert_ne!(base.rgba, ital.rgba, "italique");
    assert_ne!(base.rgba, sous.rgba, "souligné");
    assert!(ink(&gras) > ink(&base), "le gras ajoute de l'encre");
    // Le soulignement est une barre horizontale sous le texte : une ligne presque aussi large que le mot.
    let (a, b) = ink_columns(&sous).unwrap();
    let barre = (0..sous.height).filter(|&y| ((a..=b).filter(|&x| alpha(&sous, x, y) > 200).count() as u32) * 10 >= (b - a) * 9).count();
    assert!(barre >= 1, "aucune barre de soulignement");
    assert!(last_ink_row(&sous).unwrap() > last_ink_row(&base).unwrap(), "le souligné descend plus bas");
    // Sans soulignement, aucune barre.
    let sans = (0..base.height).filter(|&y| ((a..=b).filter(|&x| alpha(&base, x, y) > 200).count() as u32) * 10 >= (b - a) * 9).count();
    assert_eq!(sans, 0);
}

#[test]
fn le_souligne_est_dessine_sous_chaque_ligne() {
    let mut r = renderer();
    let s = TextStyle { underline: true, ..style(48) };
    let sans = style(48);
    let deux = r.render(&req("un\ndeux", &s, 900)).image;
    let ref_deux = r.render(&req("un\ndeux", &sans, 900)).image;
    let une = r.render(&req("un", &s, 900)).image;
    let ref_une = r.render(&req("un", &sans, 900)).image;
    // Chaque ligne gagne de l'encre sous elle.
    let gain_deux = ink(&deux) - ink(&ref_deux);
    let gain_une = ink(&une) - ink(&ref_une);
    assert!(gain_deux > gain_une, "{gain_deux} contre {gain_une}");
}

#[test]
fn une_police_inconnue_se_replie_sur_archivo() {
    let mut r = renderer();
    let inconnue = TextStyle { font: "Police Qui N'Existe Pas".into(), ..style(48) };
    let a = r.render(&req("Repli", &inconnue, 600)).image;
    let b = r.render(&req("Repli", &style(48), 600)).image;
    assert_eq!(a.rgba, b.rgba);
    assert!(r.font_families().iter().any(|f| f == "Archivo"));
}

#[test]
fn la_taille_suit_la_hauteur_du_canevas() {
    let mut r = renderer();
    let s = style(100);
    let plein = r.layout(&TextRequest { canvas_height: 1080, ..req("Mesure", &s, 2000) });
    let moitie = r.layout(&TextRequest { canvas_height: 540, ..req("Mesure", &s, 2000) });
    assert_eq!(plein.font_px, 100.0);
    assert_eq!(moitie.font_px, 50.0);
    assert!(moitie.line_height * 2 >= plein.line_height - 1 && moitie.line_height * 2 <= plein.line_height + 1);
}

#[test]
fn le_meme_rendu_est_identique_octet_par_octet() {
    let s = TextStyle { italic: true, underline: true, bold: true, align: TextAlign::Right, ..style(52) };
    let a = renderer().render(&req(PHRASE, &s, 640));
    let b = renderer().render(&req(PHRASE, &s, 640));
    assert_eq!(a.image.rgba, b.image.rgba);
    let mut r = renderer();
    let c = r.render(&req(PHRASE, &s, 640));
    let d = r.render(&req(PHRASE, &s, 640));
    assert_eq!(c.image.rgba, d.image.rgba);
    assert_eq!(a.image.rgba, c.image.rgba);
}

#[test]
fn la_taille_de_migration_tient_sur_une_ligne_dans_la_boite() {
    let mut r = renderer();
    let s = style(0);
    let text = "Le direct commence bientôt";
    // Cadre de la scène livrée : 80 % de 1920 sur 16 % de 1080.
    for (w, h) in [(1536u32, 172u32), (300, 172), (1536, 60), (100, 400)] {
        let size = r.fit_size(text, &s, w, h, 1080);
        assert!((8..=400).contains(&size), "{size}");
        let haut = ((h as f32 / LINE_HEIGHT_RATIO).floor() as u32).clamp(8, 400);
        assert!(size <= haut, "ligne plus haute que le cadre : {size} pour {h}");
        let l = r.layout(&TextRequest { text, style: &TextStyle { size: Some(size), ..s.clone() }, width: 100_000, canvas_height: 1080, color: [255; 3] });
        assert_eq!(l.lines, 1);
        let natural = r.natural_width(text, &TextStyle { size: Some(size), ..s.clone() }, 1080);
        assert!(natural <= w as f32 + 0.5 || size == 8, "{size} : {natural} > {w}");
        if size < haut {
            let plus = r.natural_width(text, &TextStyle { size: Some(size + 1), ..s.clone() }, 1080);
            assert!(plus > w as f32, "{size} n'est pas la plus grande taille : {plus} <= {w}");
        }
    }
}

#[test]
fn un_texte_vide_donne_une_image_transparente_d_une_ligne() {
    let mut r = renderer();
    let out = r.render(&req("", &style(48), 400));
    assert_eq!(out.image.width, 400);
    assert_eq!(out.image.height, out.layout.line_height);
    assert_eq!(ink(&out.image), 0);
}

#[test]
fn les_polices_proposees_sont_triees_sans_doublon() {
    let r = renderer();
    let f = r.font_families();
    let mut sorted = f.clone();
    sorted.sort_by_key(|n| n.to_lowercase());
    sorted.dedup();
    assert_eq!(f, sorted);
    assert!(f.contains(&"Archivo".to_string()));
}

#[test]
fn l_italique_n_est_jamais_coupe_au_bord_droit_du_cadre() {
    let mut r = renderer();
    let s = TextStyle { italic: true, ..style(56) };
    for width in (300..=480).step_by(11) {
        let out = r.render(&req("Bienvenue à tous, installez-vous : merci d'être là", &s, width));
        let (_, last) = ink_columns(&out.image).expect("du texte");
        assert!(last < width - 1, "largeur {width} : encre jusqu'à la dernière colonne ({last})");
    }
}
