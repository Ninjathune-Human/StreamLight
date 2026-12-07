use studio_core::chat::{Badge, ChatMessage, Fragment};

fn sample() -> ChatMessage {
    ChatMessage {
        color: None,
        id: "m1".into(),
        user_id: "1234".into(),
        login: "alice".into(),
        display_name: "Alice".into(),
        text: "Kappa @bob salut".into(),
        badges: vec![Badge { set_id: "moderator".into(), id: "1".into(), info: "".into() }],
        fragments: vec![
            Fragment::Emote { id: "25".into(), name: "Kappa".into(), animated: false },
            Fragment::Mention { login: "bob".into(), text: "@bob".into() },
            Fragment::Text(" salut".into()),
        ],
    }
}

#[test]
fn aller_retour_json() {
    let m = sample();
    let json = serde_json::to_string(&m).unwrap();
    let back: ChatMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(m, back);
}

#[test]
fn chaque_fragment_survit() {
    for f in sample().fragments {
        let json = serde_json::to_string(&f).unwrap();
        let back: Fragment = serde_json::from_str(&json).unwrap();
        assert_eq!(f, back);
    }
}

#[test]
fn badge_survit() {
    let b = Badge { set_id: "subscriber".into(), id: "12".into(), info: "14".into() };
    let back: Badge = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
    assert_eq!(b, back);
}

#[test]
fn la_couleur_absente_n_ecrit_rien_dans_le_json_et_un_ancien_json_reste_lisible() {
    let m = sample();
    let json = serde_json::to_string(&m).unwrap();
    assert!(!json.contains("color"), "{json}");
    // Ancien JSON sans le champ : lisible, couleur absente.
    let back: ChatMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(back.color, None);
    let mut colore = sample();
    colore.color = Some("#FF00AA".into());
    let json = serde_json::to_string(&colore).unwrap();
    assert!(json.contains("\"color\":\"#FF00AA\""));
    assert_eq!(serde_json::from_str::<ChatMessage>(&json).unwrap(), colore);
}

#[test]
fn normalize_color_accepte_seulement_rrggbb() {
    use studio_core::chat::normalize_color;
    assert_eq!(normalize_color("#00ff7f").as_deref(), Some("#00FF7F"));
    assert_eq!(normalize_color(" #00FF7F ").as_deref(), Some("#00FF7F"));
    for mauvais in ["", "#", "00FF7F", "#00FF7", "#00FF7FF", "#00FF7G", "#ééééé"] {
        assert_eq!(normalize_color(mauvais), None, "{mauvais}");
    }
}
