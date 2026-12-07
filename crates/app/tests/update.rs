//! Mise à jour de l'application : logique pure et machine d'états, sans réseau ni installateur réel.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use studio_app::update::{
    parse_latest, parse_version, verify_file, CheckOutcome, Launcher, UpdateSource, Updater, Version, INSTALLER_NAME, REPO_PREFIX,
};

fn temp_dir() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("studio-update-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Réponse de `releases/latest` pour `tag`, avec un installateur de `size` octets et l'empreinte `digest`.
fn latest_json(tag: &str, size: u64, digest: &str) -> String {
    format!(
        r#"{{"tag_name":"{tag}","draft":false,"prerelease":false,"assets":[
          {{"name":"{INSTALLER_NAME}","state":"uploaded","size":{size},"digest":"{digest}",
            "browser_download_url":"{REPO_PREFIX}{tag}/{INSTALLER_NAME}"}}]}}"#
    )
}

fn release_for(bytes: &[u8], tag: &str) -> String {
    latest_json(tag, bytes.len() as u64, &format!("sha256:{}", sha(bytes)))
}

// ------------------------------------------------------------------------------------------ numéros

#[test]
fn les_numeros_de_version_se_lisent_et_se_comparent() {
    assert_eq!(parse_version("v0.1.22"), Some(Version(0, 1, 22)));
    assert_eq!(parse_version("0.1.22"), Some(Version(0, 1, 22)));
    assert_eq!(parse_version("0.0.0"), Some(Version(0, 0, 0)));
    for bad in ["", "v", "0.1", "v0.1.x", "0.1.22.4", "v0.1.22-beta", " 0.1.22", "0.1.-3", "latest", "v0.1.99999999999"] {
        assert_eq!(parse_version(bad), None, "{bad:?}");
    }
    assert!(Version(0, 1, 10) > Version(0, 1, 9), "comparaison numérique, pas alphabétique");
    assert!(Version(0, 2, 0) > Version(0, 1, 99));
    assert_eq!(Version(0, 1, 22).tag(), "v0.1.22");
}

// ------------------------------------------------------------------------------------------ lecture de l'API

#[test]
fn la_reponse_latest_donne_version_adresse_taille_et_empreinte() {
    let r = parse_latest(&release_for(b"abc", "v0.1.22")).unwrap();
    assert_eq!(r.version, Version(0, 1, 22));
    assert_eq!(r.url, format!("{REPO_PREFIX}v0.1.22/{INSTALLER_NAME}"));
    assert_eq!(r.size, 3);
    assert_eq!(r.sha256, sha(b"abc"));
}

#[test]
fn une_reponse_inattendue_est_refusee() {
    let good = sha(b"abc");
    let ok = |extra: &str| latest_json("v0.1.22", 3, &format!("sha256:{good}")).replace("\"draft\":false", extra);
    assert!(parse_latest(&ok("\"draft\":false")).is_ok());
    assert!(parse_latest(&ok("\"draft\":true")).is_err(), "brouillon");
    assert!(parse_latest(&ok("\"draft\":false").replace("\"prerelease\":false", "\"prerelease\":true")).is_err(), "préversion");
    let cases = [
        ("pas du JSON".to_string(), "illisible"),
        ("{}".to_string(), "sans tag"),
        (latest_json("v0.1", 3, &format!("sha256:{good}")), "numéro illisible"),
        (latest_json("v0.1.22", 3, &format!("sha256:{good}")).replace(INSTALLER_NAME, "autre.exe"), "installateur absent"),
        (latest_json("v0.1.22", 3, &format!("sha256:{good}")).replace(REPO_PREFIX, "https://github.com/autre/depot/releases/download/"), "autre dépôt"),
        (latest_json("v0.1.22", 3, &format!("sha256:{good}")).replace(REPO_PREFIX, "http://github.com/Ninjathune-Human/StreamLight/releases/download/"), "pas en https"),
        (latest_json("v0.1.22", 3, &format!("sha256:{good}")).replace("v0.1.22/", "v0.1.21/"), "adresse d'une autre version"),
        (latest_json("v0.1.22", 3, "").replace(",\"digest\":\"\"", ""), "digest absent"),
        (latest_json("v0.1.22", 3, &good), "digest sans préfixe"),
        (latest_json("v0.1.22", 3, "sha1:abcd"), "autre algorithme"),
        (latest_json("v0.1.22", 3, "sha256:abcd"), "empreinte trop courte"),
        (latest_json("v0.1.22", 3, &format!("sha256:{}", "z".repeat(64))), "empreinte non hexadécimale"),
        (latest_json("v0.1.22", 0, &format!("sha256:{good}")), "taille nulle"),
        (latest_json("v0.1.22", 900_000_000, &format!("sha256:{good}")), "taille démesurée"),
        (latest_json("v0.1.22", 3, &format!("sha256:{good}")).replace("uploaded", "starter"), "fichier pas encore envoyé"),
    ];
    for (body, why) in cases {
        assert!(parse_latest(&body).is_err(), "{why}");
    }
}

// ------------------------------------------------------------------------------------------ taille et empreinte

#[test]
fn la_taille_et_l_empreinte_sont_controlees_sur_le_fichier() {
    let dir = temp_dir();
    let file = dir.join("setup.exe");
    std::fs::write(&file, b"abc").unwrap();
    let r = parse_latest(&release_for(b"abc", "v0.1.22")).unwrap();
    assert!(verify_file(&file, &r).is_ok());
    std::fs::write(&file, b"abd").unwrap();
    let e = verify_file(&file, &r).unwrap_err().to_string();
    assert!(e.contains("empreinte"), "{e}");
    std::fs::write(&file, b"abcd").unwrap();
    let e = verify_file(&file, &r).unwrap_err().to_string();
    assert!(e.contains("taille"), "{e}");
    assert!(verify_file(&dir.join("absent.exe"), &r).is_err());
}

// ------------------------------------------------------------------------------------------ moteur factice

#[derive(Default)]
struct FakeSource {
    latest: Mutex<Option<String>>,
    payload: Mutex<Vec<u8>>,
    download_error: Mutex<Option<String>>,
    downloads: AtomicUsize,
    /// Appelé pendant le téléchargement (pour simuler le début d'un direct).
    during: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    latest_calls: AtomicUsize,
}

#[async_trait]
impl UpdateSource for FakeSource {
    async fn latest(&self) -> Result<String, String> {
        self.latest_calls.fetch_add(1, Ordering::SeqCst);
        self.latest.lock().unwrap().clone().ok_or_else(|| "hors ligne".to_string())
    }
    async fn download(&self, _url: &str, dest: &Path, progress: &(dyn Fn(u64, u64) + Send + Sync)) -> Result<(), String> {
        self.downloads.fetch_add(1, Ordering::SeqCst);
        if let Some(e) = self.download_error.lock().unwrap().clone() {
            return Err(e);
        }
        let data = self.payload.lock().unwrap().clone();
        progress(data.len() as u64 / 2, data.len() as u64);
        if let Some(f) = self.during.lock().unwrap().as_ref() {
            f();
        }
        std::fs::write(dest, &data).map_err(|e| e.to_string())?;
        progress(data.len() as u64, data.len() as u64);
        Ok(())
    }
}

#[derive(Default)]
struct FakeLauncher {
    launched: Mutex<Vec<PathBuf>>,
    fail: Mutex<Option<String>>,
}

impl Launcher for FakeLauncher {
    fn launch(&self, installer: &Path) -> Result<(), String> {
        if let Some(e) = self.fail.lock().unwrap().clone() {
            return Err(e);
        }
        assert!(installer.is_file(), "l'installateur doit exister au lancement");
        self.launched.lock().unwrap().push(installer.to_path_buf());
        Ok(())
    }
}

struct Env {
    dir: PathBuf,
    source: Arc<FakeSource>,
    launcher: Arc<FakeLauncher>,
    updater: Arc<Updater>,
    exited: Arc<AtomicBool>,
}

fn env(current: &str) -> Env {
    let dir = temp_dir();
    let source = Arc::new(FakeSource::default());
    let launcher = Arc::new(FakeLauncher::default());
    let updater = Arc::new(Updater::new(current, dir.clone(), source.clone(), launcher.clone()));
    Env { dir, source, launcher, updater, exited: Arc::new(AtomicBool::new(false)) }
}

impl Env {
    fn publish(&self, payload: &[u8], tag: &str) {
        *self.source.payload.lock().unwrap() = payload.to_vec();
        *self.source.latest.lock().unwrap() = Some(release_for(payload, tag));
    }
    fn install(&self, live: bool) -> Result<(), studio_app::CommandError> {
        let exited = self.exited.clone();
        self.updater.install(Arc::new(move || live), Arc::new(move || exited.store(true, Ordering::SeqCst)))
    }
    async fn settled(&self) -> studio_app::update::UpdateDto {
        for _ in 0..200 {
            let s = self.updater.state(false);
            if s.phase != "downloading" {
                return s;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("téléchargement jamais terminé");
    }
}

// ------------------------------------------------------------------------------------------ recherche

#[tokio::test]
async fn une_version_plus_recente_est_proposee_une_plus_ancienne_ou_egale_non() {
    let e = env("0.1.21");
    assert_eq!(e.updater.state(false).available, None);
    e.publish(b"abc", "v0.1.22");
    assert_eq!(e.updater.check().await, CheckOutcome::Available);
    let s = e.updater.state(false);
    assert_eq!((s.current.as_str(), s.available.as_deref(), s.phase.as_str(), s.blocked), ("0.1.21", Some("v0.1.22"), "idle", false));
    e.publish(b"abc", "v0.1.21");
    assert_eq!(e.updater.check().await, CheckOutcome::Current, "même version : à jour");
    assert_eq!(e.updater.state(false).available, None);
    e.publish(b"abc", "v0.1.5");
    assert_eq!(e.updater.check().await, CheckOutcome::Current, "plus ancienne : à jour");
}

#[tokio::test]
async fn une_construction_locale_0_0_0_voit_toute_version_publiee() {
    let e = env("0.0.0");
    e.publish(b"abc", "v0.1.1");
    assert_eq!(e.updater.check().await, CheckOutcome::Available);
}

#[tokio::test]
async fn sans_reseau_ou_sur_reponse_inattendue_la_recherche_echoue_sans_rien_changer() {
    let e = env("0.1.21");
    e.publish(b"abc", "v0.1.22");
    e.updater.check().await;
    *e.source.latest.lock().unwrap() = None;
    assert_eq!(e.updater.check().await, CheckOutcome::Failed);
    assert_eq!(e.updater.state(false).available.as_deref(), Some("v0.1.22"), "l'état connu est gardé");
    *e.source.latest.lock().unwrap() = Some("{\"tag_name\":\"v0.1.30\"}".to_string());
    assert_eq!(e.updater.check().await, CheckOutcome::Failed);
    assert_eq!(e.updater.state(false).available.as_deref(), Some("v0.1.22"));
}

#[tokio::test(start_paused = true)]
async fn la_recherche_automatique_part_une_minute_apres_le_demarrage_puis_toutes_les_24_heures() {
    let e = env("0.1.21");
    e.publish(b"abc", "v0.1.22");
    let u = e.updater.clone();
    let task = tokio::spawn(async move { u.run_schedule(Duration::from_secs(60), Duration::from_secs(24 * 3600)).await });
    tokio::time::sleep(Duration::from_secs(59)).await;
    assert_eq!(e.source.latest_calls.load(Ordering::SeqCst), 0, "rien avant la première minute");
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(e.source.latest_calls.load(Ordering::SeqCst), 1);
    tokio::time::sleep(Duration::from_secs(24 * 3600 - 10)).await;
    assert_eq!(e.source.latest_calls.load(Ordering::SeqCst), 1, "une requête par jour, pas plus");
    tokio::time::sleep(Duration::from_secs(20)).await;
    assert_eq!(e.source.latest_calls.load(Ordering::SeqCst), 2);
    task.abort();
}

// ------------------------------------------------------------------------------------------ installation

#[tokio::test]
async fn l_installation_telecharge_controle_lance_et_quitte() {
    let e = env("0.1.21");
    e.publish(b"installateur", "v0.1.22");
    e.updater.check().await;
    e.install(false).unwrap();
    let s = e.settled().await;
    assert_eq!(s.phase, "installing", "{s:?}");
    assert!(e.exited.load(Ordering::SeqCst), "l'application quitte après le lancement");
    let launched = e.launcher.launched.lock().unwrap().clone();
    assert_eq!(launched.len(), 1);
    assert!(launched[0].starts_with(&e.dir), "le fichier est sous le dossier de mise à jour");
    assert_eq!(std::fs::read(&launched[0]).unwrap(), b"installateur");
}

/// Instance unique : `on_exit` est ce qui libère le verrou de l'instance (l'enveloppe y appelle `destroy` puis
/// quitte). L'installateur doit déjà tourner à ce moment-là, et le relancement `/R` de l'installateur, qui
/// démarre un nouveau processus sans argument, ne doit trouver aucun verrou : on ne le libère donc ni plus tôt
/// (l'installateur n'aurait pas démarré, l'application resterait ouverte sans verrou) ni jamais.
#[tokio::test]
async fn le_verrou_d_instance_est_libere_apres_le_lancement_de_l_installateur() {
    let e = env("0.1.21");
    e.publish(b"installateur", "v0.1.22");
    e.updater.check().await;
    let calls = Arc::new(AtomicUsize::new(0));
    let launched_before_exit = Arc::new(AtomicBool::new(false));
    {
        let (calls, flag, launcher) = (calls.clone(), launched_before_exit.clone(), e.launcher.clone());
        e.updater
            .install(
                Arc::new(|| false),
                Arc::new(move || {
                    calls.fetch_add(1, Ordering::SeqCst);
                    flag.store(!launcher.launched.lock().unwrap().is_empty(), Ordering::SeqCst);
                }),
            )
            .unwrap();
    }
    assert_eq!(e.settled().await.phase, "installing");
    assert_eq!(calls.load(Ordering::SeqCst), 1, "une seule libération");
    assert!(launched_before_exit.load(Ordering::SeqCst), "l'installateur tourne déjà quand le verrou est libéré");
}

#[tokio::test]
async fn une_empreinte_differente_refuse_supprime_et_ne_lance_rien() {
    let e = env("0.1.21");
    e.publish(b"installateur", "v0.1.22");
    // GitHub annonce l'empreinte de l'original, le fichier reçu est autre (même taille).
    *e.source.payload.lock().unwrap() = b"installateuR".to_vec();
    e.updater.check().await;
    e.install(false).unwrap();
    let s = e.settled().await;
    assert_eq!(s.phase, "failed");
    assert!(s.error.as_deref().unwrap().contains("empreinte"), "{s:?}");
    assert!(e.launcher.launched.lock().unwrap().is_empty());
    assert!(!e.exited.load(Ordering::SeqCst));
    let left: Vec<_> = std::fs::read_dir(&e.dir).unwrap().flatten().map(|f| f.file_name()).collect();
    assert!(left.is_empty(), "rien ne reste : {left:?}");
}

#[tokio::test]
async fn une_taille_differente_refuse_de_meme() {
    let e = env("0.1.21");
    e.publish(b"installateur", "v0.1.22");
    *e.source.payload.lock().unwrap() = b"court".to_vec();
    e.updater.check().await;
    e.install(false).unwrap();
    let s = e.settled().await;
    assert_eq!(s.phase, "failed");
    assert!(s.error.as_deref().unwrap().contains("taille"), "{s:?}");
    assert!(e.launcher.launched.lock().unwrap().is_empty());
}

#[tokio::test]
async fn un_telechargement_en_echec_dit_de_verifier_la_connexion() {
    let e = env("0.1.21");
    e.publish(b"abc", "v0.1.22");
    *e.source.download_error.lock().unwrap() = Some("connexion coupée".to_string());
    e.updater.check().await;
    e.install(false).unwrap();
    let s = e.settled().await;
    assert_eq!(s.phase, "failed");
    assert!(s.error.as_deref().unwrap().contains("connexion"), "{s:?}");
    assert!(e.launcher.launched.lock().unwrap().is_empty());
    // Un nouvel essai est possible.
    *e.source.download_error.lock().unwrap() = None;
    e.install(false).unwrap();
    assert_eq!(e.settled().await.phase, "installing");
}

#[tokio::test]
async fn un_installateur_qui_ne_demarre_pas_est_signale() {
    let e = env("0.1.21");
    e.publish(b"abc", "v0.1.22");
    *e.launcher.fail.lock().unwrap() = Some("autorisation refusée".to_string());
    e.updater.check().await;
    e.install(false).unwrap();
    let s = e.settled().await;
    assert_eq!(s.phase, "failed");
    assert!(s.error.as_deref().unwrap().contains("autorisation"), "{s:?}");
    assert!(!e.exited.load(Ordering::SeqCst), "l'application reste ouverte");
}

#[tokio::test]
async fn rien_ne_se_telecharge_ni_ne_s_installe_pendant_un_direct() {
    let e = env("0.1.21");
    e.publish(b"abc", "v0.1.22");
    e.updater.check().await;
    let s = e.updater.state(true);
    assert!(s.blocked && s.available.as_deref() == Some("v0.1.22"), "{s:?}");
    assert!(e.install(true).is_err());
    assert_eq!(e.source.downloads.load(Ordering::SeqCst), 0);
    assert!(!e.updater.state(false).blocked);
}

#[tokio::test]
async fn un_direct_qui_commence_pendant_le_telechargement_arrete_avant_l_installation() {
    let e = env("0.1.21");
    e.publish(b"abc", "v0.1.22");
    e.updater.check().await;
    let live = Arc::new(AtomicBool::new(false));
    let l2 = live.clone();
    *e.source.during.lock().unwrap() = Some(Box::new(move || l2.store(true, Ordering::SeqCst)));
    let l3 = live.clone();
    let exited = e.exited.clone();
    e.updater.install(Arc::new(move || l3.load(Ordering::SeqCst)), Arc::new(move || exited.store(true, Ordering::SeqCst))).unwrap();
    let s = e.settled().await;
    assert_eq!(s.phase, "idle", "{s:?}");
    assert!(e.launcher.launched.lock().unwrap().is_empty());
    assert!(!e.exited.load(Ordering::SeqCst));
    assert!(std::fs::read_dir(&e.dir).unwrap().next().is_none(), "le fichier est supprimé");
}

#[tokio::test]
async fn sans_mise_a_jour_connue_ou_pendant_un_telechargement_installer_est_refuse() {
    let e = env("0.1.21");
    assert!(e.install(false).is_err(), "rien à installer");
    e.publish(b"abc", "v0.1.22");
    e.updater.check().await;
    e.install(false).unwrap();
    assert!(e.install(false).is_err(), "déjà en cours");
    e.settled().await;
}

// ------------------------------------------------------------------------------------------ au redémarrage

#[tokio::test]
async fn au_redemarrage_la_mise_a_jour_installee_est_annoncee_une_seule_fois() {
    let e = env("0.1.21");
    e.publish(b"abc", "v0.1.22");
    e.updater.check().await;
    e.install(false).unwrap();
    e.settled().await;
    // La nouvelle version démarre avec le même dossier.
    let after = Updater::new("0.1.22", e.dir.clone(), e.source.clone(), e.launcher.clone());
    assert_eq!(after.state(false).installed.as_deref(), Some("Mise à jour vers v0.1.22 installée."));
    assert_eq!(after.state(false).installed, None, "une seule fois");
    assert!(std::fs::read_dir(&e.dir).unwrap().next().is_none(), "installateur et repère supprimés");
}

#[tokio::test]
async fn une_installation_qui_n_a_pas_abouti_n_est_pas_annoncee() {
    let e = env("0.1.21");
    e.publish(b"abc", "v0.1.22");
    e.updater.check().await;
    e.install(false).unwrap();
    e.settled().await;
    let same = Updater::new("0.1.21", e.dir.clone(), e.source.clone(), e.launcher.clone());
    assert_eq!(same.state(false).installed, None);
    assert!(std::fs::read_dir(&e.dir).unwrap().next().is_none());
}
