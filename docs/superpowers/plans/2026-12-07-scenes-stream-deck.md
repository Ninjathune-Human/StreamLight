# Glisser une scène vers le Stream Deck Neo, étape 1 : plan

Spec : `docs/superpowers/specs/2026-12-07-scenes-vers-stream-deck-design.md`.

1. Vérifier dans la documentation : tauri-plugin-drag (commande `start_drag`, API globale, permission `drag:default`), tauri-plugin-single-instance (premier plugin, fonctionnalité `deep-link`, rappel `(app, argv, cwd)`, `destroy`), tauri-plugin-deep-link (schéma dans `plugins.deep-link.desktop.schemes`, adresse transmise en argument sous Windows, `register`), fichier `.url` (`[InternetShortcut]`, `URL`, `IconFile`, `IconIndex`), conteneur `.ico` qui enveloppe un PNG.
2. Tests Rust d'abord : identifiants (`crates/core/tests/scene.rs`), adresses, contenu du `.url`, conteneur `.ico`, noms de fichiers, synchronisation du dossier (`crates/app/tests/shortcuts.rs`), identifiants complétés sur un fichier existant et raccourcis suivant les scènes (`crates/app/tests/app.rs`), demandes de scène reçues (`crates/app/tests/host.rs`), libération du verrou d'instance après le lancement de l'installateur (`crates/app/tests/update.rs`).
3. Code : `Scene.id` (stable, enregistré dans `scenes.json`, complété à la lecture), `crates/app/src/shortcuts.rs`, `AppCore` (synchronisation au démarrage et à chaque enregistrement), `AppHost` (demande de scène en attente), commandes `scene_shortcut`, `set_scene_icon`, `open_shortcuts_folder`, `take_scene_request` (contrat 36 vers 40).
4. Enveloppe Tauri : instance unique en premier plugin, deep-link, drag ; schéma `streamlight` dans `tauri.conf.json` ; permission `drag:default` ; événement `scene-demandee` ; verrou d'instance libéré avant la sortie de la mise à jour (le relancement `/R` ne doit pas être avalé).
5. Interface : glisser hors de la bande (souris et stylet, 8 px au-delà du bord), icône 256 px dessinée depuis la vignette, ligne « Ouvrir le dossier des raccourcis » dans Paramètres, écoute de l'événement de scène demandée, API simulée ; tests Playwright (bureau et iPad).
6. Workflow : l'étape « Essai de démarrage » lance `obs-leger.exe` et non le premier `.exe` du dossier.
7. Orchestrateur : critère C44, porte humaine 27, DECISIONS.md, STATE.md, README.
