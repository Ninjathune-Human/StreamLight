use std::time::{Duration, SystemTime};

use studio_engine::{snapshot, EngineStats};

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000_000)
}

fn sample_stats() -> EngineStats {
    EngineStats { bitrate_kbps: 6000, dropped_frames: 3, fps: 59.9, cpu_pct: 12.5, gpu_pct: 30.0 }
}

#[test]
fn direct_non_demarre_donne_zero() {
    let s = snapshot(EngineStats::default(), None, None, now());
    assert_eq!(s.uptime_secs, 0);
}

#[test]
fn demarre_il_y_a_une_heure() {
    let s = snapshot(EngineStats::default(), None, Some(now() - Duration::from_secs(3600)), now());
    assert_eq!(s.uptime_secs, 3600);
}

#[test]
fn spectateurs_inconnus_donnent_none() {
    let s = snapshot(EngineStats::default(), None, None, now());
    assert_eq!(s.viewers, None);
}

#[test]
fn spectateurs_zero_restent_distincts_de_none() {
    let s = snapshot(EngineStats::default(), Some(0), None, now());
    assert_eq!(s.viewers, Some(0));
}

#[test]
fn horloge_en_arriere_donne_zero() {
    let s = snapshot(EngineStats::default(), None, Some(now() + Duration::from_secs(10)), now());
    assert_eq!(s.uptime_secs, 0);
}

#[test]
fn duree_tronquee_a_la_seconde() {
    let started = now() - Duration::from_millis(3_600_900);
    let s = snapshot(EngineStats::default(), None, Some(started), now());
    assert_eq!(s.uptime_secs, 3600);
}

#[test]
fn mesures_du_moteur_inchangees() {
    let s = snapshot(sample_stats(), Some(42), None, now());
    assert_eq!(s.engine, sample_stats());
    assert_eq!(s.viewers, Some(42));
}

#[test]
fn duree_enorme_sans_panique() {
    let end = SystemTime::UNIX_EPOCH + Duration::from_secs(u64::MAX / 4);
    let started = SystemTime::UNIX_EPOCH;
    let s = snapshot(EngineStats::default(), None, Some(started), end);
    assert_eq!(s.uptime_secs, u64::MAX / 4);
}
