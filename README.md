![StreamLight](banner.png)

[Français](#français) · [English](#english)

---

## Français

# StreamLight

Un studio de diffusion Twitch léger pour Windows : choisir une scène, régler le son, partir en direct.

### Pourquoi

- Deux sources seulement, l'écran et la webcam, et cinq scènes prêtes : Démarrage (avec compte à rebours), Jeu, Jeu + Webcam, Webcam, Fin.
- Un mixeur simple (micro, jeu) et un aperçu fluide en fenêtre native.
- Le tchat Twitch sur l'iPad en second écran : lire, écrire, bannir, nommer modérateur, masquer les bots.

### Fonctionnement

Moteur de diffusion libobs piloté par un cœur Rust, interface web dans une fenêtre Tauri. Connexion Twitch par code d'appareil, sans mot de passe ni secret. La clé de diffusion n'est jamais affichée ni écrite sur le disque. La page de tchat est servie sur le réseau local et jumelée à l'iPad par code QR.

Mise à jour : chaque changement de l'appli publie une version GitHub ; StreamLight la repère (un point sur Paramètres) et l'installe en un clic, jamais pendant un direct. Contrôle de la taille et de l'empreinte SHA-256 avant lancement.

### Licences

Projet sous GPL-3.0 (voir `LICENSE`). Polices Inter et Fraunces : SIL OFL 1.1 (voir `THIRD-PARTY-NOTICES.md`).

Développement, construction, état du projet : [`docs/DEVELOPPEMENT.md`](docs/DEVELOPPEMENT.md).

---

## English

# StreamLight

A lightweight Twitch streaming studio for Windows: pick a scene, set the sound, go live.

### Why

- Two sources only, the screen and the webcam, and five ready scenes: Starting (with countdown), Game, Game + Webcam, Webcam, Ending.
- A simple mixer (microphone, game) and a smooth preview in a native window.
- Twitch chat on an iPad as a second screen: read, write, ban, make moderator, hide bots.

### How it works

libobs streaming engine driven by a Rust core, web interface in a Tauri window. Twitch sign-in by device code, no password or secret. The stream key is never displayed nor written to disk. The chat page is served on the local network and paired with the iPad by QR code.

Updates: each app change publishes a GitHub release; StreamLight spots it (a dot on Settings) and installs it in one click, never during a live. Size and SHA-256 are checked before launch.

### License

Project under GPL-3.0 (see `LICENSE`). Fonts Inter and Fraunces: SIL OFL 1.1 (see `THIRD-PARTY-NOTICES.md`).

Development, build, project status: [`docs/DEVELOPPEMENT.md`](docs/DEVELOPPEMENT.md) (in French).
