# Portes humaines

Seules interruptions autorisées de l'utilisateur, en dehors d'une action irréversible.

1. Identifiant client de l'application Twitch (client id) : à créer sur la console développeur de Twitch (type public, flux d'appareil). L'application le demande elle-même au premier lancement (formulaire à deux champs : identifiant client et nom de la chaîne) ; aucun fichier du dépôt ne le contient.
2. Accès au dépôt : demandé une seule fois, au départ.
3. Test réel de stream de 5 minutes sur le PC : à la fin.
4. Vérification de la page de tchat sur l'iPad : à la fin. Cas à essayer en plus : coupure réseau pendant un direct (le flux mort n'est pas détecté, l'interface reste « en direct »), VPN actif sur le PC (adresse du code QR), relance de l'application PC avec l'iPad déjà ouvert (la page doit demander de rescanner le code).
5. FAIT : licence du projet = GPL-3.0-only (décision de l'utilisateur), fichier LICENSE à la racine.
6. Première exécution de la chaîne d'intégration : pousser sur GitHub, ouvrir l'onglet Actions et lire le résultat des jobs. Rien du workflow ni de `src-tauri` n'a pu être compilé ou lancé dans l'environnement de développement (voir les lignes du 2026-12-05 de `DECISIONS.md`) ; chaque échec est à corriger d'après le journal.
7. Réglage du dépôt : Settings, Pages, source « GitHub Actions » (sans cela le déploiement échoue). Si les étiquettes sont protégées, autoriser le déplacement de l'étiquette `deploye`.
8. Installateur Windows : lancer le workflow à la main avec l'entrée `bundle`, lire le journal du job `bundle` (liste des fichiers de `src-tauri/obs-runtime`, liste du dossier d'installation silencieuse, essai de démarrage de 15 s) puis télécharger l'artefact et l'installer. Les binaires OBS sont désormais prévus dans l'installateur (ressources de bundle, vérification de `obs.dll` dans le journal), mais RIEN n'est prouvé avant ce premier run : emplacement des ressources à côté de l'exécutable, contenu exact de la sortie de `cargo obs-build`, démarrage réel. Aucune commande locale ne peut valider Windows. À faire avant le test de la porte 3.
9. FAIT : tests Rust sous Windows (espace de travail et enveloppe `src-tauri`) et préparation des binaires OBS pour ces tests : verts au run #5 (c8bc1bb) sans annotation, donc rendus bloquants (`--no-fail-fast` conservé). Seul l'essai de démarrage de l'application installée (job `bundle`) reste non bloquant.
