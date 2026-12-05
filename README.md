![OBS léger](banner.png)

# OBS léger

Un studio de diffusion pour Twitch, écrit en Rust avec une interface web dans une fenêtre Tauri. Il vise le geste simple : choisir une scène, régler le son, partir en direct. Une page de tchat s'ouvre sur l'iPad, jumelée par un code QR.

Page de présentation : publiée par GitHub Pages à partir de `index.html` (voir « Intégration continue »).

## État du projet

Ce qui est écrit et testé ici, sur Linux :

- le coeur de l'application, la connexion Twitch, la clé de diffusion, le serveur de la page de tchat et l'hôte de configuration (`cargo test --workspace`) ;
- la fenêtre principale web (`cd ui && npx playwright test`), avec une API simulée.

Ce qui n'a jamais été compilé ni lancé, faute de Windows et de Tauri dans l'environnement de développement :

- l'enveloppe Tauri (`src-tauri/`) ;
- le moteur OBS réel (`crates/engine`, libobs) ;
- le workflow `.github/workflows/build.yml`.

La première exécution de la chaîne d'intégration et un test réel sous Windows sont donc les vraies preuves. La liste précise est dans `orchestrator/DECISIONS.md` (lignes du 2026-12-05) et `orchestrator/human-gates.md`.

Limite connue : l'installateur ne contient pas encore les binaires d'OBS (`obs.dll` et ses modules). Sans eux, l'application installée ne démarre pas.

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

## Banderole

`banner.png` (1280 par 320) se refabrique avec `node tools/make-banner.mjs` (Chromium de Playwright, voir l'en-tête du script).

## Test humain (porte 3 et 4)

Après installation sur le PC (et copie des binaires OBS, voir plus haut), avec l'iPad sur le même réseau :

1. Direct de 5 minutes : connexion Twitch par le code affiché, changement de scène, démarrer puis arrêter le direct (confirmation en deux temps), lecture des statistiques (durée, spectateurs, mesures du moteur).
2. Fermer la fenêtre pendant le direct : la confirmation apparaît, « Rester » ne coupe rien.
3. iPad : ouvrir la section iPad, scanner le code QR, lire le tchat, envoyer un message, appui long sur un message (bannir, modérer, masquer), interrupteur des bots.
4. Coupure réseau pendant un direct (débrancher le câble ou couper le Wi-Fi quelques secondes) : le flux mort n'est pas détecté, l'interface reste « en direct » ; noter ce qui se passe à la reconnexion.
5. VPN actif sur le PC : l'adresse du code QR iPad doit rester celle du réseau local (sinon la page ne s'ouvre pas sur l'iPad).
6. Relancer l'application PC avec la page iPad déjà ouverte : la page doit afficher « Rescannez le code sur l'ordinateur » (nouveau jeton à chaque lancement) au lieu de reconnecter sans fin ; rescanner le code rétablit le tchat.

La liste complète des portes humaines est dans `orchestrator/human-gates.md`.

## Licence

Les polices Inter et Fraunces (SIL Open Font License 1.1) sont décrites dans `THIRD-PARTY-NOTICES.md`, avec le texte de la licence.

`crates/engine` (studio-engine), `crates/app` (studio-app) et `src-tauri` sont en GPL-3.0-only, car ils lient libobs. Les autres crates portent encore la mention MIT dans leurs métadonnées. Le choix de licence du projet reste à trancher (`orchestrator/human-gates.md`, porte 5) ; il n'y a pas encore de fichier LICENSE.
