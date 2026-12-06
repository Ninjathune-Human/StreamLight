use std::time::{Duration, SystemTime, UNIX_EPOCH};
use studio_core::countdown::Countdown;

fn cd(secs: u64) -> Countdown {
    Countdown::new(Duration::from_secs(secs))
}

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_000_000)
}

#[test]
fn sans_depart_la_duree_entiere_est_figee() {
    assert_eq!(cd(90).display(None, now()), "01:30");
    assert_eq!(cd(90).display(None, now() + Duration::from_secs(3600)), "01:30");
    assert_eq!(cd(300).remaining(None, now()), Duration::from_secs(300));
}

#[test]
fn depuis_le_depart_il_decroit() {
    let c = cd(300);
    assert_eq!(c.display(Some(now()), now()), "05:00");
    assert_eq!(c.display(Some(now()), now() + Duration::from_secs(10)), "04:50");
    assert_eq!(c.display(Some(now()), now() + Duration::from_secs(299)), "00:01");
}

#[test]
fn a_zero_il_reste_a_zero() {
    let c = cd(60);
    assert_eq!(c.display(Some(now()), now() + Duration::from_secs(60)), "00:00");
    assert_eq!(c.display(Some(now()), now() + Duration::from_secs(10_000)), "00:00");
    assert_eq!(c.remaining(Some(now()), now() + Duration::from_secs(10_000)), Duration::ZERO);
}

#[test]
fn plus_d_une_heure_affiche_les_heures() {
    assert_eq!(cd(3661).display(None, now()), "01:01:01");
    assert_eq!(cd(3600).display(None, now()), "01:00:00");
    assert_eq!(cd(59).display(None, now()), "00:59");
    assert_eq!(cd(0).display(None, now()), "00:00");
}

#[test]
fn l_horloge_qui_recule_ne_fait_pas_paniquer_et_garde_la_duree_entiere() {
    let c = cd(120);
    assert_eq!(c.display(Some(now()), now() - Duration::from_secs(50)), "02:00");
    let early = UNIX_EPOCH - Duration::from_secs(1000);
    let _ = c.display(Some(UNIX_EPOCH + Duration::from_secs(4_000_000_000)), early);
}

#[test]
fn les_fractions_de_seconde_sont_arrondies_au_dessus() {
    let c = Countdown::new(Duration::from_millis(1500));
    assert_eq!(c.display(None, now()), "00:02");
    assert_eq!(Countdown::new(Duration::from_millis(3_599_500)).display(None, now()), "01:00:00");
    assert_eq!(Countdown::new(Duration::from_millis(59_500)).display(None, now()), "01:00");
}
