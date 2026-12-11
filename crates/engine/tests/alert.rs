//! Alerte de sub côté moteur : le moteur simulé garde ce qu'on lui donne, et l'ordre des couches du moteur réel
//! (obs.rs ne se compile que sous Windows : l'ordre est vérifié sur le texte de `populate`).

use std::path::Path;

use studio_core::alert::{Grid, GridRect};
use studio_engine::{FakeEngine, StreamEngine};

#[test]
fn le_moteur_simule_garde_la_geometrie_les_videos_et_les_pseudos() {
    let mut e = FakeEngine::new();
    let record = e.alert_handle();
    let (grid, rect) = (Grid { w: 240, h: 135 }, GridRect { x: 30, y: 40, w: 180, h: 45 });
    e.set_alert_layout(grid, rect);
    assert!(e.play_alert(Path::new("alertes/sub/alerte.webm")));
    e.set_alert_name(Some("pseudo-a.png".into()));
    e.set_alert_name(None);
    let r = record.lock().unwrap();
    assert_eq!(r.layout, Some((grid, rect)));
    assert_eq!(r.plays, [Path::new("alertes/sub/alerte.webm")]);
    assert_eq!(r.names, [Some("pseudo-a.png".into()), None]);
}

#[test]
fn le_moteur_simule_peut_refuser_la_video() {
    let mut e = FakeEngine::new();
    e.alert_handle().lock().unwrap().refuse = true;
    assert!(!e.play_alert(Path::new("x.webm")));
    assert!(e.alert_handle().lock().unwrap().plays.is_empty());
}

#[test]
fn les_couches_du_moteur_reel_sont_dans_l_ordre_contenu_tchat_pseudo_video_transition() {
    let src = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/obs.rs")).unwrap();
    // Sous Windows, git peut livrer les fins de ligne en CRLF.
    let src = src.replace("\r\n", "\n");
    let populate = &src[src.find("fn populate(").expect("populate")..];
    let populate = &populate[..populate.find("\n    }\n").expect("fin de populate")];
    let rang = |m: &str| populate.find(m).unwrap_or_else(|| panic!("{m} absent de populate"));
    let ordre = [rang("self.add_item("), rang("self.add_chat(slot"), rang("self.add_chat_emotes("), rang("self.add_alert_name("), rang("self.add_alert(slot"), rang("self.add_transition(")];
    assert!(ordre.windows(2).all(|w| w[0] < w[1]), "ordre des couches : {ordre:?}");
}
