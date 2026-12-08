use studio_core::webcam_image::WebcamImage;

fn img(b: i32, c: i32, w: i32) -> WebcamImage {
    WebcamImage { brightness: b, contrast: c, warmth: w }
}

#[test]
fn le_neutre_ne_change_rien_au_filtre() {
    let n = WebcamImage::default();
    assert!(n.is_neutral());
    let s = n.filter_settings();
    assert_eq!((s.brightness, s.contrast, s.color_multiply), (0.0, 0.0, 0x00FF_FFFF));
    assert!(!img(1, 0, 0).is_neutral() && !img(0, -1, 0).is_neutral() && !img(0, 0, 1).is_neutral());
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
