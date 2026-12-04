# Scripts de vérification

Une commande de critère qui a besoin d'un tube, de `||` ou de `|` sous une autre forme vit ici, en script, et `criteria.md` l'appelle.
Exemple de ligne : `C07 | Le journal ne contient pas d'erreur | bash orchestrator/checks/no-errors.sh | code 0`
Le script sort avec le code 0 en cas de réussite.
