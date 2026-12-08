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
