# Plan : audit UI-UX, lot B (composants)

Spec : `docs/superpowers/specs/2026-12-13-audit-ui-ux-design.md` (règles communes, lot B1 à B6, ajout au lot B de « Décisions de l'utilisateur après le lot A »). Un commit, une version. Rien du lot C, pas de Rust, pas de `obs.rs` ni de `src-tauri`.

1. Captures « avant » : `/tmp/lot-b/capture.mjs` (PC 1440 x 900, iPad 1024 x 1366, iPhone 390 x 844 ; fiche de scène avec Webcam dépliée et Image ouverte, menu d'une pastille, menu de la fiche, panneau des profils avec la liste des catégories, menu du profil, Paramètres (et son menu Caméra), mixeur à quatre tranches, page de tchat claire et sombre avec les options ouvertes), rejouée à l'identique pour les captures « après » et comparée par vue.
2. Tests d'abord, `ui/tests/composants.spec.ts` (projets `main-desktop` et `main-ipad`) : les cinq tests du lot B (interrupteur sur les deux pages et aux deux pointeurs, choix de Paramètres, surfaces flottantes, curseurs, Monter et Descendre) et le test du titre iPhone. Les constater en échec, puis les faire passer.
3. B2 : un interrupteur de 34 x 20 (48 x 28 au tactile) dans `main.css` et `chat.css`, mêmes jetons ; la colonne de la ligne de calque passe de 44 à 48 px au tactile ; zone de clic de 44 x 44 aussi sur la page de tchat.
4. B3 : Caméra, Micro, Vocal (et Format, même liste, même objet) prennent la pastille à encoche des calques (`pastille-bouton`, `--h-compact`), nom complet dans `title`.
5. B4 : une seule règle de fond, filet, ombre et rayon pour `.popover` et `.pf-menu` ; menus d'options à marge 4, écart 2, options de rayon `--r-2` ; panneaux à marge 16.
6. B5 : le curseur d'image prend la règle du capuchon et de la piste du curseur du mixeur (règles groupées), reste un `input type="range"`.
7. B6 : flèches droites pour Monter et Descendre.
8. Ajout : le titre de l'en-tête iPhone prend la largeur de son texte (`min-inline-size: max-content`), sans changer de taille ni déplacer ses voisins.
9. Captures « après », différence chiffrée par vue, tableau des écarts voulus.
10. Livraison : critère C62, point humain 45, décisions, `orchestrator/run-checks.sh` vert, un commit, push, CI complète, version publiée vérifiée en ligne.

Limite connue : le rendu du capuchon horizontal sous WebView2 et Safari d'iOS (`-webkit-slider-runnable-track` à 44 px, centrage du capuchon) et celui de `min-inline-size: max-content` dans la grille de l'en-tête ne se vérifient que sur appareil.
