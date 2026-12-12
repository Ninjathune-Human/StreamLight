//! Alerte de sub : manifeste, cadre, pseudo, dessin du cartouche (comparé à la page de référence) et séquence.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use studio_core::alert::*;
use studio_core::format::OutputFormat;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sl-alert-{tag}-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')', ' '], ""));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write(dir: &Path, id: &str, json: &str, with_files: bool) -> PathBuf {
    let d = dir.join(id);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("alerte.json"), json).unwrap();
    if with_files {
        std::fs::write(d.join("alerte.webm"), b"x").unwrap();
        std::fs::write(d.join("poster.png"), b"x").unwrap();
    }
    d
}

fn manifest(id: &str, on: u32, off: u32, end: u32) -> String {
    format!(
        r#"{{"schema":1,"id":"{id}","name":{{"fr":"Alerte","en":"Alert"}},"duration_ms":{end},"name_on_ms":{on},"name_off_ms":{off},"grid":{{"w":240,"h":135}},"rect":{{"x":30,"y":40,"w":180,"h":45}},"video":"alerte.webm","poster":"poster.png"}}"#
    )
}

#[test]
fn un_manifeste_valide_est_lu() {
    let dir = temp_dir("ok");
    let d = write(&dir, "sub", &manifest("sub", 750, 5970, 6900), true);
    let a = load_alert(&d).unwrap();
    assert_eq!((a.id.as_str(), a.name.as_str(), a.duration_ms, a.name_on_ms, a.name_off_ms), ("sub", "Alerte", 6900, 750, 5970));
    assert_eq!((a.grid, a.rect), (Grid { w: 240, h: 135 }, GridRect { x: 30, y: 40, w: 180, h: 45 }));
    assert_eq!(a.video, d.join("alerte.webm"));
}

#[test]
fn un_manifeste_invalide_est_refuse() {
    let dir = temp_dir("ko");
    // Instants dans le désordre, hors de la durée, cartouche hors de la grille, identifiant différent du dossier.
    for (nom, json) in [
        ("a", manifest("a", 5970, 750, 6900)),
        ("b", manifest("b", 750, 6900, 6900)),
        ("c", manifest("c", 0, 5970, 6900)),
        ("d", manifest("autre", 750, 5970, 6900)),
        ("e", manifest("e", 750, 5970, 6900).replace("\"w\":180", "\"w\":230")),
        ("f", manifest("f", 750, 5970, 6900).replace("\"schema\":1", "\"schema\":2")),
        ("g", manifest("g", 750, 5970, 6900).replace("alerte.webm", "../alerte.webm")),
        ("h", "pas du json".to_string()),
    ] {
        let d = write(&dir, nom, &json, true);
        assert!(load_alert(&d).is_err(), "{nom} devrait être refusé");
    }
    assert!(load_alert(&write(&dir, "sans-fichiers", &manifest("sans-fichiers", 750, 5970, 6900), false)).is_err());
    assert!(load_alert(&dir.join("absent")).is_err());
}

#[test]
fn l_alerte_livree_est_lisible() {
    let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../alertes/sub");
    let a = load_alert(&d).unwrap();
    assert_eq!((a.name_on_ms, a.name_off_ms, a.duration_ms), (750, 5970, 6900));
    assert_eq!(a.rect, GridRect { x: 30, y: 40, w: 180, h: 45 });
}

#[test]
fn le_cadre_est_contenu_et_centre_dans_chaque_format() {
    let grid = Grid { w: 240, h: 135 };
    let rect = GridRect { x: 30, y: 40, w: 180, h: 45 };
    let cadre = |f: OutputFormat| Frame::for_canvas(f.size(), grid);
    assert_eq!(cadre(OutputFormat::R16x9), Frame { x: 0, y: 0, w: 1920, h: 1080, cell: 8 });
    assert_eq!(cadre(OutputFormat::R21x9), Frame { x: 320, y: 0, w: 1920, h: 1080, cell: 8 });
    assert_eq!(cadre(OutputFormat::R4x3), Frame { x: 0, y: 135, w: 1440, h: 810, cell: 6 });
    assert_eq!(cadre(OutputFormat::R16x9).rect_px(rect), (240, 320, 1440, 360));
    assert_eq!(cadre(OutputFormat::R21x9).rect_px(rect), (560, 320, 1440, 360));
    assert_eq!(cadre(OutputFormat::R4x3).rect_px(rect), (180, 375, 1080, 270));
}

#[test]
fn le_pseudo_garde_le_nom_d_affichage_s_il_est_dans_la_table() {
    assert_eq!(display_nick("PixelPanda_42", "pixelpanda_42"), "PIXELPANDA_42");
    assert_eq!(display_nick("Panda!", "panda"), "PANDA!");
    assert_eq!(display_nick("  Ninja  ", "ninja"), "NINJA");
}

#[test]
fn le_pseudo_prend_l_identifiant_si_le_nom_a_d_autres_caracteres() {
    assert_eq!(display_nick("Pâté", "pate_fr"), "PATE_FR");
    assert_eq!(display_nick("ひらがな", "hiragana99"), "HIRAGANA99");
    assert_eq!(display_nick("Sub-Man", "subman"), "SUBMAN");
    // Un caractère encore inconnu dans l'identifiant est omis ; rien du tout : ANONYME.
    assert_eq!(display_nick("é", "a-b"), "AB");
    assert_eq!(display_nick("é", ""), "ANONYME");
    assert_eq!(display_nick("", ""), "ANONYME");
}

#[test]
fn le_pseudo_est_borne_a_25_caracteres() {
    let long = "a".repeat(40);
    assert_eq!(display_nick(&long, &long).chars().count(), 25);
    assert_eq!(display_mention(&"x".repeat(60)).chars().count(), 28);
    assert_eq!(display_mention("Resub 3 mois"), "RESUB 3 MOIS");
}

#[test]
fn la_taille_suit_la_longueur() {
    let t: Vec<u32> = [1, 9, 10, 14, 15, 25].into_iter().map(nick_scale).collect();
    assert_eq!(t, [3, 3, 2, 2, 1, 1]);
}

const RECT: GridRect = GridRect { x: 30, y: 40, w: 180, h: 45 };
const GRID: Grid = Grid { w: 240, h: 135 };

/// Une image de référence tirée de la page : pseudo, mention, puis 45 rangées de 180 lettres.
fn reference(n: usize) -> (String, String, Vec<String>) {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/data/cartouche-{n}.txt"))).unwrap();
    let mut l = text.lines().map(str::to_string);
    (l.next().unwrap(), l.next().unwrap(), l.collect())
}

fn lettre(p: &[u8]) -> char {
    match (p[0], p[1], p[2]) {
        (0x17, 0x10, 0x2b) => 'N',
        (0x8a, 0x3d, 0xff) => 'V',
        (0xff, 0xe8, 0x3a) => 'J',
        (0xff, 0x7a, 0x1a) => 'O',
        (0x29, 0xe6, 0xff) => 'C',
        _ => '?',
    }
}

fn compare(n: usize, cell: u32) {
    let (nick, mention, rows) = reference(n);
    assert_eq!(nick.chars().count(), n);
    let img = render_card(&display_nick(&nick, ""), &display_mention(&mention), RECT, GRID, cell);
    assert_eq!((img.width, img.height), (180 * cell, 45 * cell));
    assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
    for (y, row) in rows.iter().enumerate() {
        for (x, want) in row.chars().enumerate() {
            // Chaque pixel du cartouche, et tous les pixels réels de son gros pixel, ont la couleur de la page.
            for (dy, dx) in [(0, 0), (cell - 1, cell - 1), (cell / 2, cell / 2)] {
                let i = (((y as u32 * cell + dy) * img.width + x as u32 * cell + dx) * 4) as usize;
                assert_eq!(lettre(&img.rgba[i..i + 3]), want, "pseudo de {n} caractères, cellule {cell} : gros pixel {x},{y}");
                assert_eq!(img.rgba[i + 3], 255);
            }
        }
    }
}

#[test]
fn le_dessin_est_celui_de_la_page_pour_9_caracteres() {
    compare(9, 1);
    compare(9, 8);
}

#[test]
fn le_dessin_est_celui_de_la_page_pour_14_caracteres() {
    compare(14, 1);
    compare(14, 6);
}

#[test]
fn le_dessin_est_celui_de_la_page_pour_25_caracteres() {
    compare(25, 1);
    compare(25, 8);
}

#[test]
fn le_cartouche_est_centre_et_en_capitales() {
    // Minuscules et capitales donnent la même image ; le pseudo est centré (autant de marge à gauche qu'à droite, à un gros pixel près).
    let a = render_card("panda", "NOUVEAU SUB", RECT, GRID, 1);
    let b = render_card("PANDA", "NOUVEAU SUB", RECT, GRID, 1);
    assert_eq!(a, b);
    let jaune = |x: u32, y: u32| lettre(&a.rgba[((y * 180 + x) * 4) as usize..][..3]) == 'J';
    let colonnes: Vec<u32> = (0..180).filter(|&x| (0..45).any(|y| jaune(x, y))).collect();
    let (gauche, droite) = (colonnes[0], 179 - colonnes[colonnes.len() - 1]);
    assert!(gauche.abs_diff(droite) <= 2, "marges {gauche} et {droite}");
}

// ---- Séquence ----------------------------------------------------------------------------------------------------

fn t0() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_000)
}
fn at(ms: u64) -> SystemTime {
    t0() + Duration::from_millis(ms)
}
const TIMING: Timing = Timing { name_on: Duration::from_millis(750), name_off: Duration::from_millis(5970), end: Duration::from_millis(6900) };
fn req(nick: &str) -> Request {
    Request { nick: nick.to_string(), mention: "NOUVEAU SUB".to_string() }
}

#[test]
fn les_instants_sont_ceux_du_manifeste() {
    let mut s = Sequencer::default();
    assert!(s.poll(at(0), &TIMING).is_empty());
    assert!(s.trigger(req("A")));
    assert_eq!(s.poll(at(0), &TIMING), vec![Step::Start(req("A"))]);
    assert!(s.poll(at(749), &TIMING).is_empty());
    assert_eq!(s.poll(at(750), &TIMING), vec![Step::ShowName]);
    assert!(s.poll(at(5969), &TIMING).is_empty());
    assert_eq!(s.poll(at(5970), &TIMING), vec![Step::HideName]);
    assert!(s.poll(at(6899), &TIMING).is_empty());
    assert_eq!(s.poll(at(6900), &TIMING), vec![Step::End]);
    assert!(!s.is_busy());
}

#[test]
fn les_alertes_se_suivent_avec_300_ms_entre_deux() {
    let mut s = Sequencer::default();
    s.trigger(req("A"));
    s.trigger(req("B"));
    assert_eq!(s.pending(), 2);
    assert_eq!(s.poll(at(0), &TIMING), vec![Step::Start(req("A"))]);
    assert_eq!(s.pending(), 1);
    // Jamais deux à la fois : B attend la fin de A, puis 300 ms.
    assert!(s.poll(at(3000), &TIMING).contains(&Step::ShowName));
    assert_eq!(s.poll(at(5970), &TIMING), vec![Step::HideName]);
    assert_eq!(s.poll(at(6900), &TIMING), vec![Step::End]);
    assert!(s.poll(at(7199), &TIMING).is_empty());
    assert_eq!(s.poll(at(7200), &TIMING), vec![Step::Start(req("B"))]);
    // Les instants de B se comptent depuis son départ.
    assert!(s.poll(at(7200 + 749), &TIMING).is_empty());
    assert_eq!(s.poll(at(7200 + 750), &TIMING), vec![Step::ShowName]);
}

#[test]
fn trois_alertes_de_suite_passent_dans_l_ordre() {
    let mut s = Sequencer::default();
    for n in ["A", "B", "C"] {
        s.trigger(req(n));
    }
    let mut vus = Vec::new();
    let mut ms = 0;
    while s.is_busy() && ms < 40_000 {
        for step in s.poll(at(ms), &TIMING) {
            if let Step::Start(r) = step {
                vus.push(r.nick);
            }
        }
        ms += 20;
    }
    assert_eq!(vus, ["A", "B", "C"]);
}

#[test]
fn la_file_est_limitee_a_vingt() {
    let mut s = Sequencer::default();
    for n in 0..20 {
        assert!(s.trigger(req(&n.to_string())));
    }
    assert!(!s.trigger(req("21")));
    assert_eq!(s.pending(), 20);
    // Un départ libère une place.
    s.poll(at(0), &TIMING);
    assert!(s.trigger(req("21")));
    assert!(!s.trigger(req("22")));
}

#[test]
fn l_interrupteur_coupe_ignore_les_declenchements_et_laisse_finir_l_alerte_en_cours() {
    let mut s = Sequencer::default();
    s.trigger(req("A"));
    s.trigger(req("B"));
    s.poll(at(0), &TIMING);
    s.set_enabled(false);
    assert!(!s.is_enabled());
    assert!(!s.trigger(req("C")));
    // L'alerte en cours continue, celle qui attendait est abandonnée.
    assert_eq!(s.poll(at(750), &TIMING), vec![Step::ShowName]);
    assert_eq!(s.poll(at(5970), &TIMING), vec![Step::HideName]);
    assert_eq!(s.poll(at(6900), &TIMING), vec![Step::End]);
    assert!(s.poll(at(8000), &TIMING).is_empty());
    assert!(!s.is_busy());
    s.set_enabled(true);
    assert!(s.trigger(req("D")));
    assert_eq!(s.poll(at(8000), &TIMING), vec![Step::Start(req("D"))]);
}

#[test]
fn un_tic_tres_en_retard_ne_pose_pas_un_pseudo_pour_l_oter_aussitot() {
    let mut s = Sequencer::default();
    s.trigger(req("A"));
    s.poll(at(0), &TIMING);
    assert_eq!(s.poll(at(6000), &TIMING), Vec::<Step>::new());
    assert_eq!(s.poll(at(7000), &TIMING), vec![Step::End]);
    // Un tic à l'instant de pose très en retard mais avant le retrait : le pseudo est posé, puis retiré.
    s.trigger(req("B"));
    s.poll(at(7300), &TIMING);
    assert_eq!(s.poll(at(7300 + 3000), &TIMING), vec![Step::ShowName]);
    assert_eq!(s.poll(at(7300 + 6500), &TIMING), vec![Step::HideName]);
    assert_eq!(s.poll(at(7300 + 7000), &TIMING), vec![Step::End]);
}

#[test]
fn une_alerte_que_le_moteur_refuse_est_abandonnee_sans_bloquer_la_suivante() {
    let mut s = Sequencer::default();
    s.trigger(req("A"));
    s.trigger(req("B"));
    assert_eq!(s.poll(at(0), &TIMING), vec![Step::Start(req("A"))]);
    s.abort();
    assert_eq!(s.poll(at(20), &TIMING), vec![Step::Start(req("B"))]);
}

#[test]
fn une_horloge_qui_recule_ne_panique_pas() {
    let mut s = Sequencer::default();
    s.trigger(req("A"));
    s.poll(at(5000), &TIMING);
    assert!(s.poll(at(0), &TIMING).is_empty());
}

// ---------------------------------------------------------------------------
// Annonces de sub (tranche 2)
// ---------------------------------------------------------------------------

fn notice(display: &str, login: &str, kind: SubKind) -> SubNotice {
    SubNotice { display_name: display.into(), login: login.into(), kind }
}

#[test]
fn un_nouveau_sub_donne_le_pseudo_et_la_mention_nouveau_sub() {
    let r = notice("Cool_User", "cool_user", SubKind::New).request();
    assert_eq!(r, Request { nick: "COOL_USER".into(), mention: "NOUVEAU SUB".into() });
}

#[test]
fn un_resub_annonce_le_cumul_de_mois() {
    let r = notice("Cool_User", "cool_user", SubKind::Resub { months: 15 }).request();
    assert_eq!(r.mention, "RESUB 15 MOIS");
    assert_eq!(notice("A", "a", SubKind::Resub { months: 1 }).request().mention, "RESUB 1 MOIS");
}

#[test]
fn des_subs_offerts_annoncent_le_total() {
    let r = notice("Cool_User", "cool_user", SubKind::Gift { total: 5, anonymous: false }).request();
    assert_eq!(r.mention, "5 SUBS OFFERTS");
    let un = notice("Cool_User", "cool_user", SubKind::Gift { total: 1, anonymous: false }).request();
    assert_eq!(un.mention, "1 SUB OFFERT");
}

#[test]
fn un_donateur_anonyme_s_appelle_anonyme_meme_si_un_nom_est_fourni() {
    let r = notice("Quelqu'un", "quelqu_un", SubKind::Gift { total: 2, anonymous: true }).request();
    assert_eq!(r.nick, "ANONYME");
    assert_eq!(r.mention, "2 SUBS OFFERTS");
    let vide = notice("", "", SubKind::Gift { total: 2, anonymous: false }).request();
    assert_eq!(vide.nick, "ANONYME");
}

#[test]
fn un_nom_d_affichage_hors_table_se_replie_sur_l_identifiant() {
    let r = notice("Éloïse", "eloise_tv", SubKind::New).request();
    assert_eq!(r.nick, "ELOISE_TV");
}

#[test]
fn un_total_demesure_reste_dans_la_mention() {
    let r = notice("A", "a", SubKind::Gift { total: 4_000_000_000, anonymous: false }).request();
    assert!(r.mention.chars().count() <= MAX_MENTION_CHARS, "{}", r.mention);
}
