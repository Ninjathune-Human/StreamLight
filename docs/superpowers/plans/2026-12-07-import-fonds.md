# Plan : import de fonds

Spec : `docs/superpowers/specs/2026-12-07-import-fonds-design.md`. Tests d'abord, un commit par étape.

1. Noyau (`crates/core/src/theme.rs`) : le manifeste accepte `personal` (faux par défaut) ; pour un thème personnel l'affiche est facultative, la borne de poids passe à 500 Mo et les champs inconnus restent ignorés. `ThemeClip.poster` devient facultatif, `Theme.personal` et `ThemeClip::is_image()` sont ajoutés.
2. Import (`crates/app/src/theme_import.rs`, bibliothèque `zip` 9.9.0, lue dans ses sources) : `import_background(path, themes_dir, limits)` rend le thème. Pack .zip (manifeste puis seulement les fichiers cités, taille contrôlée à la décompression, dossier temporaire puis remplacement), vidéo ou image libre (thème personnel généré, identifiant `perso-...`, affiche si image de 2 Mo au plus), refus des autres extensions. Bornes injectables pour les tests.
3. Application : commande `import_background(path)` (cœur, hôte, src-tauri), catalogue du cœur et du moteur mis à jour après import, `list_themes` sans affiche pour un thème personnel sans image.
4. Moteur (obs.rs, non compilé ici) : le Fond d'un thème dont le fichier est une image passe par `image_source`.
5. Interface : ligne « Importer… » après un filet au bas du menu Thème, dialogue natif par `window.__TAURI__.dialog.open` (plugin `tauri-plugin-dialog` 2, permission `dialog:allow-open`), refus et annulation, API simulée. Contrat à 33 commandes.
6. Orchestrateur : critères C42 et suivants, porte humaine 25, DECISIONS.md, STATE.md, run-checks complet, push, construction GitHub Actions.
