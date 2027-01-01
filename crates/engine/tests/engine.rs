use studio_core::scene::{default_scenes, ItemKind, Scene, SceneItem, Transform};
use studio_engine::{
    to_canvas_rect, AudioChannel, EngineError, EngineStats, FakeEngine, StreamConfig, StreamEngine,
};

fn scene_named(name: &str) -> Scene {
    default_scenes().into_iter().find(|s| s.name == name).expect("scène par défaut")
}

fn valid_config() -> StreamConfig {
    StreamConfig {
        rtmp_url: "rtmp://live.twitch.tv/app".into(),
        stream_key: "live_secret_key_123".into(),
        bitrate_kbps: 6000,
    }
}

#[test]
fn webcam_absente_renvoie_webcam_missing_sans_panique() {
    let mut e = FakeEngine::without_webcam();
    assert_eq!(e.apply_scene(&scene_named("Webcam")), Err(EngineError::WebcamMissing));
    assert_eq!(e.apply_scene(&scene_named("Jeu + Webcam")), Err(EngineError::WebcamMissing));
}

#[test]
fn scene_jeu_reste_applicable_sans_webcam() {
    let mut e = FakeEngine::without_webcam();
    assert_eq!(e.apply_scene(&scene_named("Jeu")), Ok(()));
    assert_eq!(e.applied_scene(), Some("Jeu"));
}

#[test]
fn webcam_presente_toutes_les_scenes_par_defaut_sont_applicables() {
    let mut e = FakeEngine::new();
    for s in default_scenes() {
        assert_eq!(e.apply_scene(&s), Ok(()), "scène {}", s.name);
        assert_eq!(e.applied_scene(), Some(s.name.as_str()));
    }
}

#[test]
fn echec_apply_scene_conserve_la_scene_precedente() {
    let mut e = FakeEngine::without_webcam();
    e.apply_scene(&scene_named("Jeu")).unwrap();
    assert!(e.apply_scene(&scene_named("Webcam")).is_err());
    assert_eq!(e.applied_scene(), Some("Jeu"));
}

#[test]
fn aucune_scene_appliquee_au_depart() {
    assert_eq!(FakeEngine::new().applied_scene(), None);
}

#[test]
fn scene_avec_element_webcam_construit_a_la_main() {
    let mut e = FakeEngine::without_webcam();
    let s = Scene {
        transition: None,
        shortcut: None,
        game_muted: false,
        id: String::new(),
        name: "Perso".into(),
        items: vec![SceneItem { kind: ItemKind::Webcam, transform: Transform::FULL, mirror: false, visible: true }],
    };
    assert_eq!(e.apply_scene(&s), Err(EngineError::WebcamMissing));
}

#[test]
fn volume_borne_a_un() {
    let mut e = FakeEngine::new();
    e.set_volume(AudioChannel::Mic, 1.5);
    assert_eq!(e.volume(AudioChannel::Mic), 1.0);
}

#[test]
fn volume_negatif_borne_a_zero() {
    let mut e = FakeEngine::new();
    e.set_volume(AudioChannel::Desktop, -0.3);
    assert_eq!(e.volume(AudioChannel::Desktop), 0.0);
}

#[test]
fn volume_nan_traite_comme_zero() {
    let mut e = FakeEngine::new();
    e.set_volume(AudioChannel::Mic, 0.7);
    e.set_volume(AudioChannel::Mic, f32::NAN);
    assert_eq!(e.volume(AudioChannel::Mic), 0.0);
}

#[test]
fn volume_infini_est_borne() {
    let mut e = FakeEngine::new();
    e.set_volume(AudioChannel::Mic, f32::INFINITY);
    assert_eq!(e.volume(AudioChannel::Mic), 1.0);
    e.set_volume(AudioChannel::Mic, f32::NEG_INFINITY);
    assert_eq!(e.volume(AudioChannel::Mic), 0.0);
}

#[test]
fn volumes_independants_par_canal() {
    let mut e = FakeEngine::new();
    e.set_volume(AudioChannel::Mic, 0.25);
    e.set_volume(AudioChannel::Desktop, 0.75);
    assert_eq!(e.volume(AudioChannel::Mic), 0.25);
    assert_eq!(e.volume(AudioChannel::Desktop), 0.75);
}

#[test]
fn le_moteur_factice_note_les_ticks_des_comptes_a_rebours() {
    let mut e = FakeEngine::new();
    assert_eq!(e.countdown_ticks(), 0);
    let t = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(5);
    e.tick_countdowns(t);
    e.tick_countdowns(t);
    assert_eq!(e.countdown_ticks(), 2);
    assert_eq!(e.last_countdown_tick(), Some(t));
}

#[test]
fn stats_a_zero_avant_le_demarrage() {
    let e = FakeEngine::new();
    assert_eq!(e.stats(), EngineStats::default());
    assert_eq!(e.stats().bitrate_kbps, 0);
    assert_eq!(e.stats().dropped_frames, 0);
    // Mesure absente : None, jamais un faux zéro.
    assert_eq!(e.stats().fps, None);
    assert_eq!(e.stats().cpu_pct, None);
    assert_eq!(e.stats().gpu_pct, None);
}

#[test]
fn stats_non_nulles_pendant_la_diffusion_puis_zero_apres_arret() {
    let mut e = FakeEngine::new();
    e.start_stream(valid_config()).unwrap();
    assert!(e.is_streaming());
    let s = e.stats();
    assert!(s.bitrate_kbps > 0 && s.fps.is_some_and(|f| f > 0.0));
    e.stop_stream();
    assert!(!e.is_streaming());
    assert_eq!(e.stats(), EngineStats::default());
}

#[test]
fn demarrage_double_renvoie_une_erreur() {
    let mut e = FakeEngine::new();
    e.start_stream(valid_config()).unwrap();
    assert_eq!(e.start_stream(valid_config()), Err(EngineError::AlreadyStreaming));
    assert!(e.is_streaming());
}

#[test]
fn arret_sans_diffusion_est_sans_effet() {
    let mut e = FakeEngine::new();
    e.stop_stream();
    assert!(!e.is_streaming());
    e.start_stream(valid_config()).unwrap();
    e.stop_stream();
    e.stop_stream();
    assert!(!e.is_streaming());
}

#[test]
fn redemarrage_possible_apres_arret() {
    let mut e = FakeEngine::new();
    e.start_stream(valid_config()).unwrap();
    e.stop_stream();
    assert_eq!(e.start_stream(valid_config()), Ok(()));
}

fn is_invalid(r: Result<(), EngineError>) -> bool {
    matches!(r, Err(EngineError::InvalidConfig(_)))
}

#[test]
fn configuration_invalide_url() {
    let mut e = FakeEngine::new();
    for url in ["", "http://live.twitch.tv/app", "twitch.tv", "rtmpx://a"] {
        let mut c = valid_config();
        c.rtmp_url = url.into();
        assert!(is_invalid(e.start_stream(c)), "url {url:?}");
    }
    assert!(!e.is_streaming());
}

#[test]
fn urls_rtmp_et_rtmps_acceptees() {
    for url in ["rtmp://a/b", "rtmps://a:443/b"] {
        let mut e = FakeEngine::new();
        let mut c = valid_config();
        c.rtmp_url = url.into();
        assert_eq!(e.start_stream(c), Ok(()), "url {url}");
    }
}

#[test]
fn configuration_invalide_cle_vide() {
    let mut e = FakeEngine::new();
    let mut c = valid_config();
    c.stream_key = String::new();
    assert!(is_invalid(e.start_stream(c)));
    let mut c = valid_config();
    c.stream_key = "   ".into();
    assert!(is_invalid(e.start_stream(c)));
}

#[test]
fn configuration_invalide_debit_hors_bornes() {
    let mut e = FakeEngine::new();
    for kbps in [0, 499, 20001, u32::MAX] {
        let mut c = valid_config();
        c.bitrate_kbps = kbps;
        assert!(is_invalid(e.start_stream(c)), "débit {kbps}");
    }
    for kbps in [500, 20000] {
        let mut e = FakeEngine::new();
        let mut c = valid_config();
        c.bitrate_kbps = kbps;
        assert_eq!(e.start_stream(c), Ok(()), "débit {kbps}");
    }
}

#[test]
fn messages_d_erreur_en_francais_sans_la_cle() {
    let mut e = FakeEngine::new();
    let mut c = valid_config();
    c.bitrate_kbps = 10;
    let err = e.start_stream(c).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("débit"), "{msg}");
    assert!(!msg.contains("live_secret_key_123"));
    assert!(EngineError::WebcamMissing.to_string().contains("webcam"));
}

#[test]
fn debug_de_stream_config_masque_la_cle() {
    let c = valid_config();
    let d = format!("{c:?} {c:#?}");
    assert!(!d.contains("live_secret_key_123"), "{d}");
    assert!(d.contains("rtmp://live.twitch.tv/app"));
    assert!(d.contains("6000"));
}

#[test]
fn le_moteur_s_utilise_via_le_trait() {
    let mut e: Box<dyn StreamEngine> = Box::new(FakeEngine::new());
    e.apply_scene(&scene_named("Jeu")).unwrap();
    e.set_volume(AudioChannel::Mic, 0.5);
    assert_eq!(e.volume(AudioChannel::Mic), 0.5);
    assert_eq!(e.stats(), EngineStats::default());
}

#[test]
fn canevas_transform_plein_ecran() {
    assert_eq!(to_canvas_rect(Transform::FULL, 1920, 1080), (0.0, 0.0, 1920.0, 1080.0));
}

#[test]
fn canevas_element_dans_le_coin_bas_droit() {
    let t = Transform { x: 0.75, y: 0.75, w: 0.25, h: 0.25 };
    assert_eq!(to_canvas_rect(t, 1920, 1080), (1440.0, 810.0, 480.0, 270.0));
}

#[test]
fn canevas_element_demi_largeur() {
    let t = Transform { x: 0.5, y: 0.0, w: 0.5, h: 1.0 };
    assert_eq!(to_canvas_rect(t, 1920, 1080), (960.0, 0.0, 960.0, 1080.0));
}

#[test]
fn canevas_transform_hors_bornes_est_borne_et_arrondi() {
    let t = Transform { x: 0.9, y: -0.5, w: 2.0, h: 0.3333 };
    assert_eq!(to_canvas_rect(t, 1920, 1080), (0.0, 0.0, 1920.0, 360.0));
}

#[test]
fn le_moteur_factice_signale_la_presence_de_la_webcam() {
    assert!(FakeEngine::new().webcam_present());
    assert!(!FakeEngine::without_webcam().webcam_present());
}

#[test]
fn le_moteur_factice_peut_etre_confie_a_un_autre_fil() {
    fn assert_send<T: Send>() {}
    assert_send::<FakeEngine>();
    assert_send::<Box<dyn StreamEngine + Send>>();
    let mut b: Box<dyn StreamEngine + Send> = Box::new(FakeEngine::new());
    let h = std::thread::spawn(move || {
        b.set_volume(AudioChannel::Mic, 0.5);
        b.volume(AudioChannel::Mic)
    });
    assert_eq!(h.join().unwrap(), 0.5);
}

#[test]
fn l_affichage_natif_suit_le_rectangle_demande_et_peut_etre_masque() {
    let mut e = FakeEngine::new();
    assert_eq!(e.native_placement(), None);
    e.native_preview_attach(0x10, 40, 120, 960, 540).unwrap();
    assert_eq!(e.native_placement(), Some((40, 120, 960, 540, true)));
    e.native_preview_place(50, 130, 1280, 720, true).unwrap();
    assert_eq!(e.native_placement(), Some((50, 130, 1280, 720, true)));
    e.native_preview_place(50, 130, 1280, 720, false).unwrap();
    assert_eq!(e.native_placement(), Some((50, 130, 1280, 720, false)));
    assert!(e.native_preview_active());
    e.native_preview_detach();
    assert_eq!(e.native_placement(), None);
    // Sans affichage, déplacer est sans effet.
    e.native_preview_place(1, 1, 2, 2, true).unwrap();
    assert_eq!(e.native_placement(), None);
}

#[test]
fn les_fractions_se_convertissent_en_pixels_pour_les_trois_formats() {
    use studio_core::format::OutputFormat;
    let t = Transform { x: 0.25, y: 0.5, w: 0.5, h: 0.5 };
    for (f, attendu) in [
        (OutputFormat::R4x3, (360.0, 540.0, 720.0, 540.0)),
        (OutputFormat::R16x9, (480.0, 540.0, 960.0, 540.0)),
        (OutputFormat::R21x9, (640.0, 540.0, 1280.0, 540.0)),
    ] {
        let (w, h) = f.size();
        assert_eq!(to_canvas_rect(t, w, h), attendu, "{}", f.id());
        assert_eq!(to_canvas_rect(Transform::FULL, w, h), (0.0, 0.0, w as f32, h as f32));
    }
}

#[test]
fn le_moteur_simule_change_de_format_hors_direct_et_le_refuse_en_direct() {
    use studio_core::format::OutputFormat;
    let mut e = FakeEngine::new();
    assert_eq!(e.output_format(), OutputFormat::R16x9);
    e.set_output_format(OutputFormat::R21x9).unwrap();
    assert_eq!(e.output_format(), OutputFormat::R21x9);
    // Les scènes se reconstruisent sans erreur dans le nouveau format.
    for s in default_scenes() {
        e.apply_scene(&s).unwrap();
    }
    e.start_stream(valid_config()).unwrap();
    assert!(e.set_output_format(OutputFormat::R4x3).is_err());
    assert_eq!(e.output_format(), OutputFormat::R21x9, "refusé : rien ne change");
    e.stop_stream();
    e.set_output_format(OutputFormat::R4x3).unwrap();
    assert_eq!(e.output_format(), OutputFormat::R4x3);
}

#[test]
fn le_moteur_simule_pose_le_filtre_a_la_premiere_valeur_non_neutre_puis_le_met_a_jour() {
    use studio_core::webcam_image::WebcamImage;
    let mut e = FakeEngine::new();
    let filtre = e.webcam_filter_handle();
    e.set_webcam_image(WebcamImage::default());
    assert_eq!(*filtre.lock().unwrap(), None, "neutre : aucun filtre");
    let un = WebcamImage { brightness: 20, contrast: 0, warmth: 0, tint: 0 };
    e.set_webcam_image(un);
    assert_eq!(*filtre.lock().unwrap(), Some(un));
    let deux = WebcamImage { brightness: 20, contrast: -10, warmth: 30, tint: 0 };
    e.set_webcam_image(deux);
    assert_eq!(*filtre.lock().unwrap(), Some(deux));
    // Retour au neutre : le filtre reste, aux valeurs neutres (libobs-wrapper n'a pas de retrait public).
    e.set_webcam_image(WebcamImage::default());
    assert_eq!(*filtre.lock().unwrap(), Some(WebcamImage::default()));
    assert_eq!(e.webcam_images_handle().lock().unwrap().len(), 4);
}
