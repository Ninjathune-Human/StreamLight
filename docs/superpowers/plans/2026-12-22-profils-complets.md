# Profils complets Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal :** choisir un profil Session Stream applique d'un coup ses scènes, sa webcam, son tchat, son alerte et son enchaînement, en plus de ses champs Twitch.

**Architecture :** les six fichiers par profil vivent dans `profils/<id>/` sous le dossier de données. Le cœur garde un `ProfileFiles` (dossier du profil actif) derrière un verrou, au lieu de six chemins figés. Une seule fonction lit un profil complet en mémoire (`load_profile`) ; elle sert au démarrage et au changement. Le changement n'installe l'état lu qu'une fois tout chargé, ce qui empêche tout mélange entre deux profils. L'interface écoute un événement `profil-applique` et relit ses réglages.

**Tech Stack :** Rust (crates `studio_core`, `studio_app`), Tauri 2, TypeScript (`ui/src/main`), Playwright.

**Spec :** `docs/superpowers/specs/2026-12-22-profils-complets-design.md`. Le plan s'appuie sur la spec : lis les deux.

## Global Constraints

- Fichiers par profil, exactement : `scenes.json`, `webcam.json`, `image-webcam.json`, `tchat.json`, `alertes.json`, `enchainement.json`. Dossier : `<dossier de données>/profils/<id du profil>/`, nommé par l'identifiant du profil, jamais par son nom.
- Restent à la racine du dossier de données :
  - `profils.json`, `audio.json`, `sortie.json`, `preview_window.json`, `pause.json` ;
  - les dossiers `musiques/`, `themes/`, `cache/` et `raccourcis/` ;
  - la configuration et les jetons.
- Les fichiers par profil de la racine ne sont jamais modifiés ni supprimés.
- Le nom du profil créé quand il n'en existe aucun est exactement `Mon profil`.
- Codes d'erreur et messages, exacts :
  - `profil_en_direct` : « Changement de profil hors direct. »
  - `profil_actif` : « Choisis un autre profil avant de supprimer celui-ci. »
- Infobulles, exactes :
  - « Changement de profil hors direct » sur les autres profils en direct ;
  - « Choisis un autre profil avant de supprimer celui-ci » sur Supprimer pour le profil actif.
- L'envoi à Twitch ne change pas : `select_profile` et la création hors direct envoient comme aujourd'hui (`push_profile`).
- `src-tauri/src/commands.rs` garde exactement 60 commandes. Ce plan n'ajoute aucune commande.
- `unsafe` est interdit hors de `crates/engine/src/preview_gpu.rs` et `crates/engine/src/shader_source.rs`.
- Le jeton Twitch et la clé de stream n'apparaissent jamais dans un journal ni dans un message.
- Les identifiants gardent `obs-leger`. Aucun nom de jeu dans le code ; les noms de jeu sont permis dans les données de test du mock.
- Tests existants : l'utilisateur a autorisé à adapter uniquement ceux listés dans la section Tests de la spec. Toute autre modification de test existant est interdite.
- `git checkout -- ui/screenshots/main` avant chaque commit. Lignes de fin de chaque commit :
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`
  `Claude-Session: https://claude.ai/code/session_01AAmNf4EDp4eepnJF2PCvUe`

## Review Focus

1. **Musique ou compte à rebours en cours au moment du changement.** Il ne doit plus rien jouer du profil précédent. La musique entendue est celle de la scène affichée du profil cible, ou aucune. Test dans la tâche 3.
2. **Caméra du profil cible absente.** Le changement réussit, avec le même avertissement de webcam qu'aujourd'hui, et sans reprendre la caméra du profil précédent. Test dans la tâche 3.
3. **Deux choix rapides de profils.** Le second attend la fin du premier. L'état final est celui d'un seul profil, entier. Test dans la tâche 3.
4. **Dossier du profil cible disparu** (supprimé à la main). Le changement échoue avec un message, et l'application reste sur le profil précédent, intact. Test dans la tâche 3.
5. **Nom de profil avec `/`, `:` ou des espaces** (« WoW : Raid/Mythique »). Le dossier porte l'identifiant, donc tout marche. Test dans la tâche 4.

---

### Task 1 : dossiers de profils et migration (crate core)

**Files :**
- Create : `crates/core/src/profile_dirs.rs`
- Modify : `crates/core/src/lib.rs` (déclarer `pub mod profile_dirs;`)
- Test : `crates/core/tests/profile_dirs.rs`

**Interfaces :**
- Consumes : `studio_core::profiles::{ProfileBook, Profile}`, `ProfileBook::new_id()`.
- Produces :
  - `pub const PROFILE_FILES: [&str; 6]`
  - `pub fn profile_dir(data_dir: &Path, id: &str) -> PathBuf` : `data_dir/profils/<id>`
  - `pub fn ensure_profile_dirs(data_dir: &Path, book: &mut ProfileBook) -> std::io::Result<bool>` : vrai si `book` a changé
  - `pub fn copy_profile_dir(data_dir: &Path, from: &str, to: &str) -> std::io::Result<()>`
  - `pub fn create_profile_dir(data_dir: &Path, id: &str) -> std::io::Result<()>` : dossier vide
  - `pub fn remove_profile_dir(data_dir: &Path, id: &str) -> std::io::Result<()>` : un dossier absent donne `Ok`

- [ ] **Step 1 : écrire les tests, qui échouent**

Tests (dossiers temporaires uniques) :
- `chaque_profil_sans_dossier_recoit_les_fichiers_de_la_racine` : la racine contient `scenes.json` (« A ») et `tchat.json` (« T »), le livre a `p1` et `p2`. Après `ensure_profile_dirs`, `profils/p1/scenes.json` et `profils/p2/scenes.json` contiennent « A », `profils/p1/tchat.json` contient « T », `profils/p1/webcam.json` n'existe pas, et les fichiers de la racine sont inchangés (mêmes octets).
- `sans_profil_mon_profil_est_cree_et_actif` : le livre vide devient un seul profil `name == "Mon profil"`, titre vide, catégorie `None`, tags vides, actif ; la fonction rend `true` ; son dossier existe.
- `sans_actif_le_premier_devient_actif` : profils `p1` et `p2`, `active == None` donnent `Some("p1")`. Un actif inconnu (`"p9"`) donne aussi `Some("p1")`.
- `un_dossier_existant_n_est_pas_ecrase` : `profils/p1/scenes.json` vaut « B », la racine vaut « A » ; après l'appel il vaut toujours « B ».
- `une_copie_interrompue_est_refaite` : un dossier `profils/p1.tmp/` (copie partielle) reste ; après l'appel, `profils/p1/` est complet et `profils/p1.tmp` n'existe plus.
- `copy_profile_dir_copie_tout` et `remove_profile_dir_absent_est_ok`.

- [ ] **Step 2 : lancer et voir l'échec**

Run : `cargo test -p studio-core --test profile_dirs`
Expected : FAIL (module absent).

- [ ] **Step 3 : implémenter `profile_dirs.rs`**

Toute copie de dossier passe par `profils/<id>.tmp`, puis `std::fs::rename` vers `profils/<id>`. Un `.tmp` restant est supprimé avant de recommencer. Seuls les fichiers de `PROFILE_FILES` présents sont copiés.

- [ ] **Step 4 : relancer, tout passe**

Run : `cargo test -p studio-core --test profile_dirs`
Expected : PASS.

- [ ] **Step 5 : commit** (« Profils : dossiers par profil et migration »)

### Task 2 : le cœur lit et écrit dans le dossier du profil actif

**Files :**
- Create : `crates/app/src/core/profile_files.rs`
- Modify : `crates/app/src/core.rs`
  - champs `scene_file`, `webcam_path`, `image_path`, `alert_path`, `chain_path` et `chat_layer_path` remplacés ;
  - lecture de démarrage extraite dans `load_profile`.
- Test : `crates/app/tests/app.rs` (section des profils, vers la ligne 2800, avec `env` / `env_in`)

**Interfaces :**
- Consumes : tâche 1 (`ensure_profile_dirs`, `profile_dir`).
- Produces :
  - `pub(crate) struct ProfileFiles { dir: PathBuf }`, avec `new(dir)`, `scenes()`, `webcam()`, `image()`, `chat_layer()`, `alerts()` et `chain()`, qui rendent chacune un `PathBuf`.
  - `pub(crate) struct LoadedProfile`, avec au moins `scenes`, `warning: Option<String>`, `webcam_pref`, `webcam_images`, `chat_layer`, `chat_text_scale`, `alert_enabled` et `theme_chain`, aux types des champs actuels d'`AppCore`.
  - `pub(crate) fn load_profile(files: &ProfileFiles, output_size: (u32, u32), music_dir: &Path) -> LoadedProfile`. Elle reprend le code de lecture actuel d'`AppCore::new` : migration de version, `migrate_sizes`, `ensure_ids` et enregistrement si besoin, musiques manquantes.
  - Champs d'`AppCore` : `data_dir: PathBuf` et `profile_files: Mutex<ProfileFiles>`.

`AppCore::new` déduit `data_dir` de `deps.scenes_path.parent()`, lance `ensure_profile_dirs` (et enregistre le livre si l'appel a rendu `true`), puis lit le profil actif avec `load_profile`. Les chemins communs restent dérivés de `data_dir`.

- [ ] **Step 1 : tests, qui échouent**
  - `les_reglages_par_profil_sont_lus_dans_le_dossier_du_profil_actif` : `env_in(dir)`, avec à la racine un `tchat.json` « shown: true » et `profils.json` à deux profils dont `p2` est actif. `profils/p2/tchat.json` est déjà présent avec « shown: false ». Attendu : `get_chat_layer().shown == false`.
  - `une_retouche_s_ecrit_dans_le_dossier_du_profil_actif_seulement` : `save_scene(...)`, puis `set_chat_layer(...)`, puis `set_sub_alert(false)`. Seuls `profils/<actif>/scenes.json`, `tchat.json` et `alertes.json` changent ; à la racine et dans l'autre profil, les octets sont inchangés.
  - `premier_lancement_sans_profil` : `list_profiles()` rend un profil « Mon profil » actif. Les scènes par défaut sont listées, et `list_profiles().active.is_some()`.
- [ ] **Step 2** : `cargo test -p studio-app --test app profil` → FAIL
- [ ] **Step 3 : implémenter** ce que décrit le bloc Interfaces. Remplace chaque usage des six anciens champs par `lock(&self.profile_files)`, et `scene_file` par `SceneFile::new(files.scenes())`.
- [ ] **Step 4** : `cargo test -p studio-app` (tout le crate, pour attraper les régressions) → PASS, sauf les tests existants que la spec autorise à adapter (ceux qui lisent les fichiers par profil à la racine). Adapte-les, et note chaque adaptation dans le rapport.
- [ ] **Step 5 : commit** (« Profils : le cœur lit le dossier du profil actif »)

### Task 3 : changer de profil

**Files :**
- Modify : `crates/app/src/core/profiles.rs` (`select_profile`) et `crates/app/src/core.rs` (installation de l'état)
- Test : `crates/app/tests/app.rs`

**Interfaces :**
- Consumes : tâche 2 (`ProfileFiles`, `LoadedProfile`, `load_profile`), `register_global`, `sync_shortcuts`, `apply_scene`, `is_streaming`.
- Produces :
  - `fn install_profile(&self, files: ProfileFiles, loaded: LoadedProfile, keep_scene_id: Option<String>) -> Result<(), CommandError>`. Elle remplace `profile_files`, le livre de scènes, la caméra et son image (moteur compris), le tchat, l'alerte et l'enchaînement. Elle réenregistre les raccourcis globaux et régénère `raccourcis/`. Elle applique la scène d'identifiant `keep_scene_id` si elle existe dans le profil cible, sinon la première.
  - Champ `switch_lock: tokio::sync::Mutex<()>`, qui sérialise les changements.
  - `select_profile(id)` :
    1. refus en direct (`profil_en_direct`) ;
    2. dossier introuvable : erreur `profil_introuvable` (« Le dossier de ce profil est introuvable. »), état inchangé ;
    3. `load_profile` du profil cible ;
    4. `install_profile` ;
    5. le profil devient actif et le livre est enregistré ;
    6. `push_profile`, comme aujourd'hui.

- [ ] **Step 1 : tests, qui échouent**
  - `changer_de_profil_applique_tout_le_profil_cible` : `p1` et `p2` ont des dossiers différents (scène « Raid » en plus, `webcam.json` « Cam B », image luminosité 20, tchat masqué, alerte coupée, enchaînement différent). Après `select_profile("p2")` : `list_scenes()` contient « Raid » ; `list_webcams().selected == Some("Cam B")` ; l'image vaut 20 ; `get_chat_layer().shown == false` ; `get_sub_alert().enabled == false` ; `get_theme_chain()` est celui de `p2`. Retour sur `p1` : tout revient.
  - `la_scene_affichee_garde_son_identifiant_sinon_la_premiere` : affichée « jeu », présente dans `p2` : elle reste affichée après le changement. Affichée « Raid », absente de `p1` : la première scène de `p1` est affichée.
  - `changer_en_direct_est_refuse` : direct démarré, `select_profile` rend une erreur `profil_en_direct`, et l'actif est inchangé.
  - Review Focus 1 : `apres_le_changement_rien_ne_joue_du_profil_precedent`. Scène à musique « intro.wav » affichée dans `p1` ; `p2` n'en a pas sur sa scène. Après le changement, aucune musique en lecture n'est relevée sur le moteur factice.
  - Review Focus 2 : `camera_du_profil_cible_absente`. Le changement réussit, et l'avertissement de webcam est le même que pour une caméra absente aujourd'hui.
  - Review Focus 3 : `deux_changements_simultanes_donnent_un_profil_entier`. On lance `select_profile("p2")` et `select_profile("p3")` avec `tokio::join!`. L'actif final et `list_scenes()` viennent du même profil.
  - Review Focus 4 : `dossier_cible_disparu`. `profils/p2/` est supprimé avant `select_profile("p2")`. L'erreur est `profil_introuvable`, l'actif reste `p1` et ses scènes restent affichées.
  - `raccourcis_et_stream_deck_suivent_le_profil` : la scène « Raid » de `p2` a le raccourci `F7`. Après le changement, l'enregistreur de raccourcis factice contient `F7`, et `raccourcis/` contient le fichier de la scène « Raid ». Retour sur `p1` : ni l'un ni l'autre.
- [ ] **Step 2** : `cargo test -p studio-app --test app profil` → FAIL
- [ ] **Step 3 : implémenter** `install_profile`, `switch_lock`, puis le nouveau `select_profile`.
- [ ] **Step 4** : `cargo test -p studio-app` → PASS
- [ ] **Step 5 : commit** (« Profils : changer de profil applique tout le profil »)

### Task 4 : créer, dupliquer, supprimer

**Files :**
- Modify : `crates/app/src/core/profiles.rs` (`create_profile`, `duplicate_profile`, `delete_profile`)
- Test : `crates/app/tests/app.rs`

**Interfaces :**
- Consumes : tâches 1 et 3.
- Produces : les mêmes signatures publiques qu'aujourd'hui.
  - `create_profile` : `create_profile_dir`, puis préremplissage depuis la chaîne. Hors direct, le profil devient actif par la même voie que `select_profile` (installation complète) et il est envoyé. En direct, il est créé sans devenir actif et sans envoi.
  - `duplicate_profile` : `copy_profile_dir` ; la copie ne devient pas active.
  - `delete_profile` : refus de l'actif (`profil_actif`) ; sinon `remove_profile_dir`.

- [ ] **Step 1 : tests, qui échouent**
  - `nouveau_profil_part_des_scenes_livrees_et_devient_actif` : partant de `p1` avec une scène « Raid », `create_profile()` donne un profil actif dont `list_scenes()` est exactement la liste par défaut d'un premier lancement.
  - `nouveau_profil_en_direct_n_est_pas_active` : direct démarré, `create_profile()` crée un profil non actif et ne fait aucun envoi au faux Twitch.
  - `dupliquer_copie_le_dossier_et_garde_les_identifiants` : les identifiants de scène de la copie sont égaux à ceux de la source, et la copie n'est pas active.
  - `supprimer_le_profil_actif_est_refuse` : erreur `profil_actif`, et rien n'est supprimé.
  - `supprimer_un_autre_profil_retire_son_dossier`, et le même cas quand le dossier est déjà absent : `Ok`.
  - Review Focus 5 : `nom_avec_barre_oblique`. Le profil renommé « WoW : Raid/Mythique » puis dupliqué, puis choisi, marche, et les dossiers créés sont `profils/p<n>`.
- [ ] **Step 2** : `cargo test -p studio-app --test app profil` → FAIL
- [ ] **Step 3 : implémenter.** Adapte les tests existants qui supprimaient le profil actif ou attendaient « aucun profil » (autorisés par la spec), et note-les.
- [ ] **Step 4** : `cargo test -p studio-core -p studio-app` → PASS
- [ ] **Step 5 : commit** (« Profils : nouveau, dupliquer et supprimer gèrent les dossiers »)

### Task 5 : interface et mock

**Files :**
- Modify : `ui/src/main/profils.ts`, `ui/src/main/main.ts`, `ui/src/main/api.ts` (mock et commentaires de contrat), `ui/src/main/index.html` (retrait de `#pf-vide`)
- Create : `ui/tests/profils-complets.spec.ts`, ajouté à `testMatch` des projets main-desktop et main-ipad de `ui/playwright.config.ts`

**Interfaces :**
- Consumes : les commandes existantes `selectProfile`, `createProfile`, `deleteProfile` et `getStatus().streaming`.
- Produces :
  - **Événement.** `profils.ts` émet `document.dispatchEvent(new CustomEvent('profil-applique'))` après tout changement de profil actif (choix, ou nouveau profil hors direct). `main.ts` l'écoute et relit, avec ses fonctions de chargement existantes : scènes, webcams et image, tchat, alerte et enchaînement.
  - **Mock** (`api.ts`). Chaque profil a son propre état : scènes, webcam, image, tchat, alerte, enchaînement. `selectProfile` refuse en direct (`profil_en_direct`), `deleteProfile` refuse l'actif (`profil_actif`).
    - Mode par défaut : un profil « Mon profil », actif (au lieu de `aucun`). Le mode `aucun` est retiré.
    - Mode `trois` : le profil « WoW » a une scène « Raid » en plus et une image de webcam de luminosité 20.

- [ ] **Step 1 : tests, qui échouent** (`?profils=trois`, souris et toucher)
  - `choisir_un_profil_change_les_scenes_et_la_webcam` : choisir « WoW » dans le panneau Session Stream fait apparaître la carte de scène « Raid » et la luminosité de la webcam vaut 20 ; revenir à « ARC Raiders » la fait disparaître.
  - `en_direct_les_autres_profils_sont_desactives` : direct démarré, les autres lignes ont `aria-disabled="true"` et le `title` exact ; un clic ne change rien ; le champ titre reste modifiable.
  - `supprimer_est_desactive_pour_le_profil_actif` : dans le menu du profil actif, Supprimer a `aria-disabled="true"` et le `title` exact.
  - `pas_d_etat_aucun_profil` : sans paramètre, le panneau montre « Mon profil » actif, et `#pf-vide` n'existe pas.
  - `attente_pendant_le_changement` : pendant le changement (mock retardé), le panneau a `aria-busy="true"`, et un second clic sur un autre profil ne lance rien.
- [ ] **Step 2** : Playwright `tests/profils-complets.spec.ts` → FAIL
- [ ] **Step 3 : implémenter.** Adapte les tests existants qui partaient de `aucun`, ou qui choisissaient un profil en direct, ou qui supprimaient le profil actif (autorisés), et note chacun.
- [ ] **Step 4 : toute la suite** `--project=main-desktop --project=main-ipad --project=unit` → PASS
- [ ] **Step 5 : commit** (« Profils : interface du changement complet de profil »)

### Task 6 : livraison

- [ ] `cargo test -p studio-core -p studio-app` et toute la suite Playwright passent.
- [ ] `git pull --rebase streamlight main`, puis `git push streamlight HEAD:main`.
- [ ] Attendre la CI. La version `v0.1.<n>` doit avoir `StreamLight-Setup.exe` et un `target_commitish` qui contient le dernier commit. Vérifier avec `gh api repos/Ninjathune-Human/StreamLight/releases/tags/v0.1.<n>`.
  - Le test de timing `shader-faisceau.spec.ts` (« sable… ») ou un 403 transitoire dans cargo-obs-build : `gh run rerun <id> --failed`.
- [ ] Captures 1440×900, échelle 1, mock `?profils=trois`, dans `/tmp/envoi/` :
  - `Profils 1 - ARC Raiders.png`
  - `Profils 2 - WoW avec Raid.png`
  - `Profils 3 - en direct grise.png`
