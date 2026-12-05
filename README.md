![StreamLight](banner.png)

# StreamLight

**FR** Un studio de diffusion Twitch léger pour Windows : choisir une scène, régler le son, partir en direct.
**EN** A lightweight Twitch streaming studio for Windows: pick a scene, set the sound, go live.

## Pourquoi / Why

**FR** Deux sources seulement (écran et webcam), cinq scènes prêtes (Démarrage avec compte à rebours, Jeu, Jeu + Webcam, Webcam, Fin), et le tchat Twitch sur l'iPad comme second écran : lire, écrire, bannir, nommer modérateur, masquer les bots.
**EN** Two sources only (screen and webcam), five ready scenes (Starting with countdown, Game, Game + Webcam, Webcam, Ending), and Twitch chat on an iPad as a second screen: read, write, ban, make moderator, hide bots.

## Fonctionnement / How it works

**FR** Moteur de diffusion libobs piloté par un coeur Rust, interface web dans une fenêtre Tauri. Connexion Twitch par code d'appareil, sans mot de passe ni secret. La clé de diffusion n'est jamais affichée ni écrite sur le disque. La page de tchat est servie sur le réseau local et jumelée à l'iPad par code QR.
**EN** libobs streaming engine driven by a Rust core, web interface in a Tauri window. Twitch sign-in by device code, no password or secret. The stream key is never displayed nor written to disk. The chat page is served on the local network and paired with the iPad by QR code.

## Licences / Licenses

**FR** Programme lié à libobs : GPL-3.0. Choix final de la licence du projet en cours. Polices Inter et Fraunces : SIL OFL 1.1 (voir `THIRD-PARTY-NOTICES.md`).
**EN** Program linked to libobs: GPL-3.0. Final project license pending. Fonts Inter and Fraunces: SIL OFL 1.1 (see `THIRD-PARTY-NOTICES.md`).

Développement, construction, état du projet : [`docs/DEVELOPPEMENT.md`](docs/DEVELOPPEMENT.md).
