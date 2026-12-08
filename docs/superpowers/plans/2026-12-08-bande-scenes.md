# Bande des scènes, piste A « mur de contrôle » (lot 5)

Spec : docs/superpowers/specs/2026-12-08-bande-scenes-design.md (maquette PNG et HTML dans le même dossier).

1. Tests d'abord (Playwright, bureau et iPad ; iPhone par la fenêtre de 390 px) : structure du moniteur, scène choisie, état violet et survol, pictogrammes, défilement avec accroche, largeurs de 168 à 226 px, captures.
2. main.ts : témoin, socle (touche, nom, pictogrammes musique, compte à rebours, tchat), classe de trame pour les scènes sans fond, `--n` posé sur la bande. Aucune commande, aucun changement de scenes.json.
3. main.css : largeur calculée sur la place libre (conteneur de la bande), liseré unique au rayon du moniteur (::after), trame de points, blocs au trait de 1 px.
4. C50, point de contrôle 33, DECISIONS, run-checks complet, push, CI complète.
