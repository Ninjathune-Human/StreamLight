use studio_core::chat::{Badge, ChatMessage, Fragment};

fn sample() -> ChatMessage {
    ChatMessage {
        id: "m1".into(),
        user_id: "1234".into(),
        login: "alice".into(),
        display_name: "Alice".into(),
        text: "Kappa @bob salut".into(),
        badges: vec![Badge { set_id: "moderator".into(), id: "1".into(), info: "".into() }],
        fragments: vec![
            Fragment::Emote { id: "25".into(), name: "Kappa".into() },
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
