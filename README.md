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

L'application ne connaît pas votre compte : au premier lancement elle demande l'identifiant client d'une application Twitch que vous créez sur la console développeur de Twitch (type « public », flux d'appareil), et le nom de votre chaîne. Cette configuration se fait une fois par lancement ; pour la changer, relancez l'application. Ensuite, le bouton de connexion ouvre la page d'activation de Twitch.

## Intégration continue

`.github/workflows/build.yml` :

1. teste le code Rust et l'interface sous Linux ;
2. compile tout sous Windows (libobs, enveloppe Tauri) ;
3. sur la branche par défaut, publie `index.html` et `banner.png` avec GitHub Pages, puis déplace l'étiquette `deploye` sur le commit déployé ;
4. construit l'installateur à la demande (déclenchement manuel).

Réglage à faire une fois dans le dépôt : Settings, Pages, source « GitHub Actions ».

## Banderole

`banner.png` (1280 par 320) se refabrique avec `node tools/make-banner.mjs` (Chromium de Playwright, voir l'en-tête du script).

## Licence

`src-tauri` est en GPL-3.0-only, car il embarque libobs. Les autres crates portent encore la mention MIT : le choix de licence du projet est une décision humaine en attente (`orchestrator/human-gates.md`, porte 5).
