# Critères d'acceptation

Un critère par ligne, format : `Cnn | description | commande | attendu`.
La commande est exécutée avec `bash -c` depuis la racine du dépôt ; le code de sortie 0 signifie réussi.
La colonne `attendu` documente le résultat pour les humains. Pas de caractère `|` dans les colonnes.
Seuls les critères dont la commande fonctionne déjà sont ajoutés. Chaque tâche ajoute ses lignes en fin de fichier.

C01 | Fichiers de l'orchestrateur valides | bash orchestrator/check-orchestrator.sh | affiche OK
