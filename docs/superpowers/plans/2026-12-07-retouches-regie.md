# Retouches de la Régie : plan

Spec : `docs/superpowers/specs/2026-12-07-retouches-regie-design.md`.

1. Tests d'abord (`ui/tests/main.spec.ts`) : boutons Actif / Coupé (débordement, marges, largeur identique, typographie du bouton secondaire de référence, cible de 44 px), scène choisie (liseré et numéro rouges, aucun point, une seule), liseré violet porté par la vignette (rayon, pas de déplacement), contraste du nom, musique sur les six scènes livrées ; test du cœur et du moteur simulé (`pause_et_fin_acceptent_une_musique...`).
2. Diagnostic « musique sur Pause et Fin », cause d'abord : les deux tests passent sans rien changer, donc pas de défaut côté interface, cœur ni moteur simulé ; rien n'est modifié, reste à observer le journal de l'appli sous Windows.
3. CSS et balisage chirurgicaux : boutons Actif / Coupé sans icône (la colonne de 70 px ne loge pas icône + libellé, 97 px), largeur réservée au plus long libellé ; liseré rouge et numéro rouge sur la scène choisie, point supprimé ; liseré violet du focus déplacé de la tuile vers la vignette.
4. Captures de référence régénérées par les tests, commitées pour ce qui change.
5. Orchestrateur : critère C45, porte humaine 28, DECISIONS.md, STATE.md par `run-checks.sh`.
