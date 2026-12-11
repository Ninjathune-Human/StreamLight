# Plan : alerte de sub, tranche 1 (sans Twitch)

Spec : `docs/superpowers/specs/2026-12-11-alerte-sub-design.md` (références : page d'animation, son, planche). Un commit, une version.

1. Tests d'abord
   - `crates/core/tests/alert.rs` : manifeste (valide, invalides, alerte livrée), cadre contenu et centré (16/9, 21/9, 4/3), pseudo (nom d'affichage, repli sur l'identifiant, 25 caractères), taille 3, 2, 1, dessin du cartouche comparé aux images de référence tirées de la page (9, 14, 25 caractères, à 1, 6 et 8 pixels par gros pixel), séquenceur (instants, file, 300 ms, limite de 20, interrupteur, tic en retard, alerte refusée, horloge qui recule).
   - `crates/engine/tests/alert.rs` : moteur simulé (géométrie, vidéos, pseudos posés et retirés, refus), ordre des couches dans `populate` d'obs.rs.
   - `crates/app/tests/app.rs` : géométrie reçue par le moteur, Tester (vidéo, pose à 750 ms, retrait à 5970 ms), image du pseudo à la taille de chaque format, trois essais de suite, interrupteur (refus, file vidée, relu après redémarrage), moteur qui refuse.
   - `ui/tests/main.spec.ts` : ligne sous Tchat, grille, hauteurs, cibles, débordement PC, iPad, iPhone, Tester, interrupteur, états au démarrage, captures ; `unit-main.spec.ts` : contrat à 60 commandes.
2. Outil `tools/alertes/` : `page.html` et `son.py` (copiés tels quels de la référence), `alertes.json`, `generer.mjs` (canvas 240 x 135 capturé, agrandi par ffmpeg en 1920 x 1080 au plus proche voisin, `yuva420p`, VP9 et Opus), `verifier.mjs` (sur le fichier encodé), `references.mjs` (images de référence des tests). Sortie : `alertes/sub/` (`alerte.webm`, `poster.png`, `alerte.json`).
3. Coeur : `studio_core::alert` (manifeste, cadre, pseudo, dessin, séquenceur pur).
4. Moteur : trois méthodes du trait (`set_alert_layout`, `play_alert`, `set_alert_name`), `FakeEngine`, `ObsEngine` (source image du pseudo puis `ffmpeg_source` de l'alerte, entre le tchat et le volet de transition ; son sur toutes les pistes ; écoute par le streamer).
5. Application : état `alertes.json`, séquenceur, minuterie de 20 ms, commandes `get_sub_alert`, `set_sub_alert`, `test_sub_alert`, `trigger_sub_alert` (pour la tranche 2).
6. Interface : api.ts, ligne « Alerte de sub » (pictogramme de cloche, pastille « Tester », interrupteur) sous Tchat.
7. Livraison : `tauri.conf.json`, workflow (vérificateur, installateur), `decider.sh`, critère C58, point humain 41, décision.

Limites connues, non vérifiables sous Linux : lecture réelle de la vidéo alpha et de son son par libobs, retard au démarrage de la vidéo, écoute par le streamer et son éventuel écho, formats 4/3 et 21/9 réels (`obs.rs` et `src-tauri` ne se compilent que sous Windows).
