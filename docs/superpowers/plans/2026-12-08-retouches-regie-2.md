# Retouches de la Régie, deuxième série : plan

Spec : `docs/superpowers/specs/2026-12-08-retouches-regie-2-design.md`.

1. Tests d'abord (`ui/tests/main.spec.ts`) : bloc plein cadre sans liseré ni rayon propres et médaillon concentrique ; ligne « Musique » des calques sur les six scènes (« Aucune » ou le fichier), choix par la rangée d'outils, entrée retirée du menu Ajouter ; vidéo du Résultat centrée et aussi grande que possible pour plusieurs positions du séparateur et tailles de fenêtre.
2. Vignettes : `data-plein` (le bloc touche les quatre bords) et `--bloc-r` (rayon concentrique) posés par `paintVignette`.
3. Musique : ligne toujours présente dans `renderCalques`, sélection de la ligne vide (`musicRow`), menu du fichier avec « Aucune » et « Ouvrir le dossier », suppression de l'entrée du menu Ajouter (balisage, styles, code).
4. Résultat : la zone centre son contenu, la ligne d'état prend la largeur de la vidéo (CSS seulement, le rectangle natif suit le DOM).
5. Orchestrateur : C46, porte 29, DECISIONS, STATE par run-checks.
