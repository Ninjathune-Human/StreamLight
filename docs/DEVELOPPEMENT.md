# StreamLight

Un studio de diffusion pour Twitch, écrit en Rust avec une interface web dans une fenêtre Tauri. Il vise le geste simple : choisir une scène, régler le son, partir en direct. Une page de tchat s'ouvre sur l'iPad, jumelée par un code QR.

Page de présentation : publiée par GitHub Pages à partir de `index.html` (voir « Intégration continue »).

## État du projet

Vérifié sur un PC Windows réel (installateur construit par la chaîne d'intégration, binaires d'OBS inclus) :

- le lancement, la connexion Twitch par code d'appareil, le tchat sur l'iPad ;
- un direct Twitch avec encodage NVENC, vidéo, son et webcam ;
- l'aperçu dans l'application, pour l'écran et pour la webcam ;
- la fenêtre d'aperçu native, très fluide, rendue directement par libobs ;
- la scène « Webcam » en plein écran, la source webcam partagée entre les scènes, le choix de la caméra et du micro, le mixeur (muet, niveaux).

Tests automatiques : `cargo test --workspace` pour le coeur, et `cd ui && npx playwright test` pour la fenêtre principale avec une API simulée. Le moteur libobs et l'enveloppe Tauri sont compilés et testés sous Windows par le workflow `.github/workflows/build.yml`. Le détail des décisions est dans `orchestrator/DECISIONS.md`, la liste des essais humains dans `orchestrator/human-gates.md`.

Limites connues : le flux mort n'est pas détecté (l'interface reste « en direct »), les statistiques de processeur, de carte graphique et d'images par seconde sont « indisponibles », et une capture qui reste noire sans erreur n'est signalée que dans le journal.

## Organisation

| Dossier | Contenu |
| --- | --- |
| `crates/core` | Types partagés, scènes, erreurs |
| `crates/engine` | Moteur de diffusion : libobs sous Windows, moteur simulé ailleurs |
| `crates/twitch` | Connexion Twitch (flux d'appareil), clé de diffusion, spectateurs |
| `crates/chat-server` | Serveur de la page de tchat pour l'iPad |
| `crates/app` | Coeur de l'application et hôte de configuration |
| `src-tauri` | Enveloppe Tauri (espace de travail Cargo à part) |
| `ui` | Fenêtre principale et page de tchat (TypeScript, tests Playwright) |
| `orchestrator` | Critères d'acceptation, décisions, portes humaines |
| `tools` | Fabrication de `banner.png` |

## Développer

Prérequis : Rust 1.92 ou plus récent, Node.js 22.

```
cargo test --workspace
cd ui && npm ci && npx playwright install chromium
npm run typecheck && npx playwright test
npm run build:main
```

Sous Linux, `src-tauri` ne se compile pas (Tauri exige GTK et WebKitGTK) et n'est pas dans l'espace de travail Cargo principal. La fenêtre se prévisualise avec l'API simulée : `cd ui && npm run dev:main`.

## Construire l'application (Windows)

```
cargo install tauri-cli --version "^2.0.0" --locked
cargo tauri build
```

La commande se lance depuis la racine du dépôt. Elle construit d'abord l'interface (`npm run build:main` dans `ui`), puis l'installateur NSIS.

## Premier lancement

L'application ne connaît pas votre compte : au premier lancement elle demande l'identifiant client d'une application Twitch que vous créez sur la console développeur de Twitch (type « public », flux d'appareil), et le nom de votre chaîne. Ensuite, le bouton de connexion ouvre la page d'activation de Twitch.

La configuration est enregistrée dans `config.json`, dans le dossier de configuration de l'utilisateur, sous `obs-leger` (sous Windows : `%APPDATA%\obs-leger\config.json`, chemin donné par `Config::default_path()`). Une fois ce fichier complet, le formulaire ne revient plus. Pour corriger une faute de frappe : fermez l'application, supprimez `config.json`, relancez-la, le formulaire reparaît. Le message d'erreur de l'application indique aussi le chemin exact. Aucun jeton n'est dans ce fichier.

Pendant un direct, fermer la fenêtre demande confirmation (« Arrêter et quitter » ou « Rester ») au lieu de couper le flux.

## Intégration continue

`.github/workflows/build.yml` :

1. teste le code Rust et l'interface sous Linux ;
2. compile tout sous Windows (libobs, enveloppe Tauri) et tente de lancer les tests, sans bloquer ;
3. sur la branche par défaut (le déclencheur nomme `main` : on suppose que c'est elle), publie `index.html` et `banner.png` avec GitHub Pages (cette page n'attend que le job Linux), puis déplace l'étiquette `deploye` sur le commit déployé ;
4. construit l'installateur à la demande (déclenchement manuel).

Réglage à faire une fois dans le dépôt : Settings, Pages, source « GitHub Actions ».

## Thème Faisceau (shader)

Le thème `faisceau` et la transition `faisceau` ne sont pas des vidéos : un effet libobs (`shaders/faisceau/faisceau.effect`, corps de dessin partagé dans `corps.hlsli`) les dessine en direct sur le GPU, par la source native `streamlight_faisceau` (`crates/engine/src/shader_source.rs`, Windows). Le ruban accélère dans les 10 dernières secondes du compte à rebours, balaie l'écran une fois au zéro, et la transition couvre l'image à la coupe (570 ms sur 1200 ms). Les règles du temps sont dans `crates/core/src/shader.rs`.

Le même corps se teste sous Linux par une page WebGL : `cd ui && npx playwright test --project=shader`. Les affiches se refabriquent avec `node tools/shaders/generer.mjs` ; `node tools/shaders/apercu.mjs` produit une vidéo d'aperçu (ffmpeg requis). Si l'effet ne compile pas sous Windows, le fond reste uni et `obs-leger.log` porte la ligne d'erreur.

## Transition Glissement

La transition `glissement` est intégrée au code (pas de dossier dans `transitions/`, pas de vidéo, pas de shader) : elle déplace les éléments Écran et Webcam au lieu de recouvrir l'écran. Sortie de 250 ms (cubique entrante) des éléments de la scène quittée absents de la scène d'arrivée, vers le bord le plus proche ; coupe ; entrée de 350 ms (cubique sortante) : un élément commun se déforme (position et taille) de sa place dans A vers sa place dans B, un élément nouveau vient du bord le plus proche. La logique (phases, temps, correspondance, reprise en cours de mouvement) est pure dans `crates/core/src/slide.rs` ; `AppCore::tick_transitions` (20 ms) applique les `Step` par `StreamEngine::slide_frames` et `slide_prepare` (positions de départ réglées avant la mise à l'antenne). Le moteur libobs (`obs.rs`) met à jour la transformation des éléments (`place_rect`, sans borner au cadre) ; aucun `unsafe`.

## Banderole

`banner.png` (1280 par 320) se refabrique avec `node tools/make-banner.mjs` (Chromium de Playwright, voir l'en-tête du script).

## Test humain (porte 3 et 4)

Après installation sur le PC, avec l'iPad sur le même réseau :

1. Direct de 5 minutes : connexion Twitch par le code affiché, changement de scène, démarrer puis arrêter le direct (confirmation en deux temps), lecture des statistiques (durée, spectateurs, mesures du moteur).
2. Fermer la fenêtre pendant le direct : la confirmation apparaît, « Rester » ne coupe rien.
3. iPad : ouvrir la section iPad, scanner le code QR, lire le tchat, envoyer un message, appui long sur un message (bannir, modérer, masquer), interrupteur des bots.
4. Coupure réseau pendant un direct (débrancher le câble ou couper le Wi-Fi quelques secondes) : le flux mort n'est pas détecté, l'interface reste « en direct » ; noter ce qui se passe à la reconnexion.
5. VPN actif sur le PC : l'adresse du code QR iPad doit rester celle du réseau local (sinon la page ne s'ouvre pas sur l'iPad).
6. Relancer l'application PC avec la page iPad déjà ouverte : la page doit afficher « Rescannez le code sur l'ordinateur » (nouveau jeton à chaque lancement) au lieu de reconnecter sans fin ; rescanner le code rétablit le tchat.

La liste complète des portes humaines est dans `orchestrator/human-gates.md`.

## Licence

La police Archivo (SIL Open Font License 1.1) est décrite dans `THIRD-PARTY-NOTICES.md`, avec le texte de la licence.

Le code de StreamLight est sous licence MIT (fichier `LICENSE` à la racine), choix de l'utilisateur du 2026-12-15 (`orchestrator/human-gates.md`, porte 5). Tous les `Cargo.toml` du projet, `ui/package.json` et les thèmes livrés portent `MIT`. Les composants tiers gardent leur licence : OBS Studio et les crates libobs (`libobs`, `libobs-simple`, `libobs-wrapper`) sont sous GPL ; l'exécutable distribué, qui contient ces crates, relève donc de la GPL-3.0 dans son ensemble.
