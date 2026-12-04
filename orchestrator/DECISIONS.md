# Décisions

Toute décision prise sans solliciter l'utilisateur est consignée ici, une entrée par décision.
Format : `AAAA-MM-JJ | sujet | décision | raison`.

2026-12-04 | agents | Fichiers dans `.claude/agents/*.md`, frontmatter `name`, `description`, `tools` | Convention Claude Code
2026-12-04 | outils | Reviewer, tester et design-critic sans écriture sur le code produit | Indépendance du jugement
2026-12-04 | critères | Réussite d'un critère = code de sortie 0 ; la colonne attendu est documentaire | Simplicité du lanceur
2026-12-04 | vérification | Code Windows (ObsEngine) non compilable sous Linux, marqué non vérifié jusqu'à une CI Windows ou la porte humaine | Limite du bac à sable
