use studio_core::format::OutputFormat;

#[test]
fn chaque_format_a_sa_taille_et_la_hauteur_reste_1080() {
    assert_eq!(OutputFormat::R4x3.size(), (1440, 1080));
    assert_eq!(OutputFormat::R16x9.size(), (1920, 1080));
    assert_eq!(OutputFormat::R21x9.size(), (2560, 1080));
}

#[test]
fn le_format_par_defaut_est_16_9_et_les_identifiants_font_l_aller_retour() {
    assert_eq!(OutputFormat::default(), OutputFormat::R16x9);
    for f in OutputFormat::ALL {
        assert_eq!(OutputFormat::from_id(f.id()), Some(f));
    }
    for mauvais in ["", "16/9", "16:10", " 21:9", "4:3 "] {
        assert_eq!(OutputFormat::from_id(mauvais), None, "{mauvais:?}");
    }
}

#[test]
fn sortie_video_taille_envoyee_bornes_et_blanc_hdr() {
    use studio_core::format::VideoOutput;
    let d = VideoOutput::default();
    assert!(d.is_valid());
    for f in OutputFormat::ALL {
        assert_eq!(d.size(f.size()), f.size());
    }
    let p720 = VideoOutput { height: 720, ..d };
    assert_eq!(p720.size((1920, 1080)), (1280, 720));
    assert_eq!(p720.size((1440, 1080)), (960, 720));
    assert_eq!(p720.size((2560, 1080)), (1708, 720));
    assert_eq!(VideoOutput { height: 900, ..d }.size((2560, 1080)), (2132, 900));
    for faux in [VideoOutput { height: 1440, ..d }, VideoOutput { fps: 0, ..d }, VideoOutput { bitrate_kbps: 8001, ..d }, VideoOutput { hdr_brightness: 101, ..d }] {
        assert!(!faux.is_valid(), "{faux:?}");
    }
    assert_eq!([-100, 0, 100].map(|v| VideoOutput { hdr_brightness: v, ..d }.sdr_white_nits()), [900, 300, 100]);
}
