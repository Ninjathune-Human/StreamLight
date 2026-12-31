![StreamLight](banner.png)

[Français](#français) · [English](#english)

---

## Français

# StreamLight

Un studio de diffusion Twitch léger pour Windows : choisir une scène, régler le son, partir en direct.

### Pourquoi

- Deux sources seulement, l'écran (au choix quand il y en a plusieurs) et la webcam, et cinq scènes prêtes : Démarrage (avec compte à rebours), Jeu, Jeu + Webcam, Webcam, Fin.
- Un mixeur simple (micro, jeu) et un aperçu fluide en fenêtre native.
- Le tchat Twitch sur l'iPad en second écran : lire, écrire, bannir, nommer modérateur, masquer les bots.

### Fonctionnement

Moteur de diffusion libobs piloté par un cœur Rust, interface web dans une fenêtre Tauri. Connexion Twitch par code d'appareil, sans mot de passe ni secret. La clé de diffusion n'est jamais affichée ni écrite sur le disque. La page de tchat est servie sur le réseau local et jumelée à l'iPad par code QR.

Mise à jour : chaque changement de l'appli publie une version GitHub ; StreamLight la repère (un point sur Paramètres) et l'installe en un clic, jamais pendant un direct. Contrôle de la taille et de l'empreinte SHA-256 avant lancement.

Stream Deck : glissez une vignette de scène hors de la bande des scènes vers une touche du Stream Deck Neo ; la touche montre ensuite la scène, même si StreamLight vient d'être lancé. Les raccourcis (`streamlight://scene/<id>`) sont dans `%APPDATA%\obs-leger\raccourcis\`, accessibles aussi par Paramètres, « Ouvrir le dossier des raccourcis ».

### Licences

Projet sous licence MIT (voir `LICENSE`). Composants embarqués, sous leur propre licence : OBS Studio (GPL-2.0 ou ultérieure), bibliothèques libobs (GPL-3.0), police Archivo (SIL OFL 1.1). Détail dans `THIRD-PARTY-NOTICES.md`.

Développement, construction, état du projet : [`docs/DEVELOPPEMENT.md`](docs/DEVELOPPEMENT.md).

---

## English

# StreamLight

A lightweight Twitch streaming studio for Windows: pick a scene, set the sound, go live.

### Why

- Two sources only, the screen (your choice when there are several) and the webcam, and five ready scenes: Starting (with countdown), Game, Game + Webcam, Webcam, Ending.
- A simple mixer (microphone, game) and a smooth preview in a native window.
- Twitch chat on an iPad as a second screen: read, write, ban, make moderator, hide bots.

### How it works

libobs streaming engine driven by a Rust core, web interface in a Tauri window. Twitch sign-in by device code, no password or secret. The stream key is never displayed nor written to disk. The chat page is served on the local network and paired with the iPad by QR code.

Updates: each app change publishes a GitHub release; StreamLight spots it (a dot on Settings) and installs it in one click, never during a live. Size and SHA-256 are checked before launch.

Stream Deck: drag a scene thumbnail out of the scene strip onto a Stream Deck Neo key; pressing the key then shows the scene, even if StreamLight was just started. The shortcuts (`streamlight://scene/<id>`) live in `%APPDATA%\obs-leger\raccourcis\`, also reachable through Settings, "Ouvrir le dossier des raccourcis".

### License

Project under MIT License (see `LICENSE`). Bundled components keep their own license: OBS Studio (GPL-2.0 or later), libobs libraries (GPL-3.0), Archivo font (SIL OFL 1.1). Details in `THIRD-PARTY-NOTICES.md`.

Development, build, project status: [`docs/DEVELOPPEMENT.md`](docs/DEVELOPPEMENT.md) (in French).
