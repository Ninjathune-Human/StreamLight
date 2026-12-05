# Portes humaines

Seules interruptions autorisées de l'utilisateur, en dehors d'une action irréversible.

1. Identifiant client de l'application Twitch (client id) : à créer sur la console développeur de Twitch (type public, flux d'appareil). L'application le demande elle-même au premier lancement (formulaire à deux champs : identifiant client et nom de la chaîne) ; aucun fichier du dépôt ne le contient.
2. Accès au dépôt : demandé une seule fois, au départ.
3. Test réel de stream de 5 minutes sur le PC : à la fin.
4. Vérification de la page de tchat sur l'iPad : à la fin. Cas à essayer en plus : coupure réseau pendant un direct (le flux mort n'est pas détecté, l'interface reste « en direct »), VPN actif sur le PC (adresse du code QR), relance de l'application PC avec l'iPad déjà ouvert (la page doit demander de rescanner le code).
5. Licence : les crates libobs sont sous GPL-3.0, le choix de licence du projet (MIT ou GPL-3.0) est à trancher avant toute distribution.
6. Première exécution de la chaîne d'intégration : pousser sur GitHub, ouvrir l'onglet Actions et lire le résultat des jobs. Rien du workflow ni de `src-tauri` n'a pu être compilé ou lancé dans l'environnement de développement (voir les lignes du 2026-12-05 de `DECISIONS.md`) ; chaque échec est à corriger d'après le journal.
7. Réglage du dépôt : Settings, Pages, source « GitHub Actions » (sans cela le déploiement échoue). Si les étiquettes sont protégées, autoriser le déplacement de l'étiquette `deploye`.
8. Installateur Windows : télécharger l'artefact du job `bundle` (déclenchement manuel du workflow) et l'installer. Les binaires OBS (`obs.dll` et ses modules) ne sont pas encore embarqués : à ajouter (ressources de bundle ou bootstrapper) avant le test de la porte 3.
9. Tests Rust sous Windows (espace de travail et enveloppe `src-tauri`) : les étapes d'essai de la CI ne bloquent pas tant que `obs.dll` n'est pas fourni ; relire leur résultat et les rendre bloquantes quand elles passent.
