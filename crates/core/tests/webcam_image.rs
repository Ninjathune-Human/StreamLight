use studio_core::webcam_image::{WebcamImage, COLOR_FILTER_ID};

fn img(b: i32, c: i32, w: i32) -> WebcamImage {
    WebcamImage { brightness: b, contrast: c, warmth: w, tint: 0 }
}

fn teinte(t: i32) -> WebcamImage {
    WebcamImage { brightness: 0, contrast: 0, warmth: 0, tint: t }
}

#[test]
fn le_neutre_ne_change_rien_au_filtre() {
    let n = WebcamImage::default();
    assert!(n.is_neutral());
    let s = n.filter_settings();
    assert_eq!((s.brightness, s.contrast, s.color_multiply), (0.0, 0.0, 0x00FF_FFFF));
    assert!(!img(1, 0, 0).is_neutral() && !img(0, -1, 0).is_neutral() && !img(0, 0, 1).is_neutral() && !teinte(1).is_neutral() && !teinte(-1).is_neutral());
}

#[test]
fn luminosite_et_contraste_vont_de_moins_a_plus_dans_les_plages_du_filtre() {
    let (bas, haut) = (img(-100, -100, 0).filter_settings(), img(100, 100, 0).filter_settings());
    assert_eq!((bas.brightness, haut.brightness), (-0.5, 0.5));
    assert_eq!((bas.contrast, haut.contrast), (-0.75, 0.75));
    for v in [-100, -50, 0, 50, 100] {
        let s = img(v, v, 0).filter_settings();
        assert!((-1.0..=1.0).contains(&s.brightness) && (-4.0..=4.0).contains(&s.contrast));
    }
}

fn canaux(m: u32) -> (u32, u32, u32) {
    (m & 0xFF, (m >> 8) & 0xFF, (m >> 16) & 0xFF)
}

#[test]
fn la_balance_des_blancs_chaud_donne_plus_de_rouge_que_de_bleu_et_froid_l_inverse() {
    let (r0, g0, b0) = canaux(img(0, 0, 0).filter_settings().color_multiply);
    assert_eq!((r0, g0, b0), (255, 255, 255), "neutre : gains égaux");
    let (r, g, b) = canaux(img(0, 0, 100).filter_settings().color_multiply);
    assert!(r > b && g > b && r >= g, "chaud : {r} {g} {b}");
    let (r, g, b) = canaux(img(0, 0, -100).filter_settings().color_multiply);
    assert!(b > r && g > r && b >= g, "froid : {r} {g} {b}");
    // Sans autre effet : aucun octet d'alpha, jamais de gain nul, progressif de part et d'autre.
    let mut avant = 255;
    for w in 0..=100 {
        let m = img(0, 0, w).filter_settings().color_multiply;
        assert_eq!(m >> 24, 0);
        let (_, _, b) = canaux(m);
        assert!(b <= avant && b >= 100);
        avant = b;
    }
}

#[test]
fn les_valeurs_hors_bornes_sont_ramenees_dans_les_bornes() {
    assert_eq!(img(500, -500, 101).clamped(), img(100, -100, 100));
    assert_eq!(img(i32::MIN, i32::MAX, -101).clamped(), img(-100, 100, -100));
    assert_eq!(img(3, -4, 5).clamped(), img(3, -4, 5));
}

#[test]
fn le_json_du_filtre_porte_les_trois_reglages() {
    let j: serde_json::Value = serde_json::from_str(&img(50, -40, 100).filter_json()).unwrap();
    assert_eq!(j["brightness"], 0.25);
    assert_eq!(j["contrast"], -0.3);
    assert!(j["color_multiply"].is_u64());
}

#[test]
fn le_filtre_est_la_version_2_de_libobs_celle_qui_lit_color_multiply() {
    // libobs 32.1.0, libobs/obs-module.c:1046 : une source enregistrée avec `.version = 2` reçoit l'identifiant
    // « <id>_v<version> ». L'identifiant nu « color_filter » est la version 1 (obsolète), qui ignore `color_multiply`.
    assert_eq!(COLOR_FILTER_ID, "color_filter_v2");
}

#[test]
fn la_teinte_verte_attenue_le_rouge_et_le_bleu_la_magenta_attenue_le_vert() {
    let (r, g, b) = canaux(teinte(-100).filter_settings().color_multiply);
    assert!(g == 255 && r < g && b < g && r == b, "vert : {r} {g} {b}");
    let (r, g, b) = canaux(teinte(100).filter_settings().color_multiply);
    assert!(r == 255 && b == 255 && g < r, "magenta : {r} {g} {b}");
    // Même ordre de grandeur que la balance des blancs : le canal le plus atténué à ±100 perd 35 % (gain 166).
    assert_eq!((canaux(teinte(-100).filter_settings().color_multiply).0, canaux(teinte(100).filter_settings().color_multiply).1), (166, 166));
    assert_eq!(canaux(img(0, 0, 100).filter_settings().color_multiply).2, 166);
    // Progressif, jamais d'octet d'alpha, jamais de gain nul ; la teinte ne touche ni luminosité ni contraste.
    let mut avant = 255;
    for t in 0..=100 {
        let s = teinte(t).filter_settings();
        assert_eq!((s.brightness, s.contrast, s.color_multiply >> 24), (0.0, 0.0, 0));
        let (_, g, _) = canaux(s.color_multiply);
        assert!(g <= avant && g >= 100);
        avant = g;
    }
}

#[test]
fn la_balance_des_blancs_et_la_teinte_se_combinent_dans_color_multiply() {
    let chaud = canaux(img(0, 0, 100).filter_settings().color_multiply);
    let magenta = canaux(teinte(100).filter_settings().color_multiply);
    let les_deux = canaux(WebcamImage { brightness: 0, contrast: 0, warmth: 100, tint: 100 }.filter_settings().color_multiply);
    let produit = |a: u32, b: u32| (f64::from(a) * f64::from(b) / 255.0).round() as u32;
    // Produit des gains, à un octet près (arrondi des deux facteurs).
    let proche = |a: u32, b: u32| a.abs_diff(b) <= 1;
    assert!(proche(les_deux.0, produit(chaud.0, magenta.0)) && proche(les_deux.1, produit(chaud.1, magenta.1)) && proche(les_deux.2, produit(chaud.2, magenta.2)), "{les_deux:?}");
    // Chaque axe garde son effet : balance sans teinte = ancien résultat, teinte sans balance = gain du vert seul.
    assert_eq!(chaud, (255, 230, 166));
    assert_eq!(magenta, (255, 166, 255));
}

#[test]
fn la_teinte_est_ramenee_dans_les_bornes_et_le_json_la_porte() {
    assert_eq!(teinte(900).clamped(), teinte(100));
    assert_eq!(teinte(-900).clamped(), teinte(-100));
    let neutre: serde_json::Value = serde_json::from_str(&WebcamImage::default().filter_json()).unwrap();
    assert_eq!(neutre["color_multiply"], 0x00FF_FFFF);
    let j: serde_json::Value = serde_json::from_str(&teinte(100).filter_json()).unwrap();
    assert_eq!(j["color_multiply"], (255u32 << 16) | (166 << 8) | 255);
    assert_eq!(j["brightness"], 0.0);
}
