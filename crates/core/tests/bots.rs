use studio_core::bots::BotFilter;
use studio_core::chat::ChatMessage;

fn msg(login: &str) -> ChatMessage {
    ChatMessage {
        color: None,
        id: "1".into(),
        user_id: "42".into(),
        login: login.into(),
        display_name: login.into(),
        text: "salut".into(),
        badges: vec![],
        fragments: vec![],
    }
}

#[test]
fn casse_ignoree() {
    let f = BotFilter::new(vec!["nightbot".into()], vec![]);
    assert!(f.is_bot("NIGHTBOT"));
}

#[test]
fn liste_personnelle_casse_mixte() {
    let f = BotFilter::new(vec![], vec!["MonBot".into()]);
    assert!(f.is_bot("monbot"));
    assert!(f.is_bot("MONBOT"));
}

#[test]
fn visible_selon_hide() {
    let mut f = BotFilter::new(vec!["nightbot".into()], vec![]);
    assert!(f.visible(&msg("nightbot")));
    f.set_hide(true);
    assert!(!f.visible(&msg("nightbot")));
    f.set_hide(false);
    assert!(f.visible(&msg("nightbot")));
}

#[test]
fn non_bot_toujours_visible() {
    let mut f = BotFilter::new(vec!["nightbot".into()], vec![]);
    assert!(f.visible(&msg("alice")));
    f.set_hide(true);
    assert!(f.visible(&msg("alice")));
}

#[test]
fn listes_vides() {
    let mut f = BotFilter::new(vec![], vec![]);
    assert!(!f.is_bot("nightbot"));
    f.set_hide(true);
    assert!(f.visible(&msg("nightbot")));
}

#[test]
fn login_vide_jamais_bot() {
    let f = BotFilter::new(vec!["".into(), "  ".into()], vec!["".into()]);
    assert!(!f.is_bot(""));
    assert!(!f.is_bot("   "));
}

#[test]
fn unicode() {
    let f = BotFilter::new(vec!["éléonore".into()], vec![]);
    assert!(f.is_bot("Éléonore"));
}

#[test]
fn espaces_ignores() {
    let f = BotFilter::new(vec!["  nightbot ".into()], vec![" MonBot\t".into()]);
    assert!(f.is_bot("nightbot"));
    assert!(f.is_bot("monbot"));
    assert!(f.is_bot(" NightBot "));
}

#[test]
fn hide_desactive_par_defaut() {
    let f = BotFilter::new(vec!["nightbot".into()], vec![]);
    assert!(f.visible(&msg("nightbot")));
}
