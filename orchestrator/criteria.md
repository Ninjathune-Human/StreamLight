# Critères d'acceptation
#
# Un critère par ligne, exactement quatre champs : `Cnn | description | commande | attendu`.
# Le séparateur est le caractère `|`. Il est interdit à l'intérieur d'un champ.
# Une commande qui a besoin d'un tube, de `||` ou de tout autre `|` doit être placée dans un script
# sous orchestrator/checks/ ; le critère appelle alors ce script (voir orchestrator/checks/README.md).
# La commande est exécutée avec `bash -c` depuis la racine du dépôt ; le code de sortie 0 signifie réussi.
# La colonne `attendu` documente le résultat pour les humains.
# Les lignes vides et les lignes commençant par `#` sont ignorées ; toute autre ligne invalide est une erreur.
# Seuls les critères dont la commande fonctionne déjà sont ajoutés. Chaque tâche ajoute ses lignes en fin de fichier.

C01 | Fichiers de l'orchestrateur valides | bash orchestrator/check-orchestrator.sh | affiche OK
C02 | Scènes par défaut et transform | cargo test -p studio-core | tous les tests passent
C03 | Compte à rebours | cargo test -p studio-core --test countdown | 11 tests passent
