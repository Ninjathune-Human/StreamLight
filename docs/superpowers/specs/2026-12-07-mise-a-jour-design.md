# Mise à jour de l'application : conception courte

Validée par l'utilisateur le 2026-12-07 (« oui » à la transposition du principe de DriverSD-Neo Custom, avec publication limitée aux poussées qui touchent l'appli).

## Intention

StreamLight se met à jour comme le driver du Stream Deck : quand le dépôt change, une version est publiée, une pastille la signale dans l'appli, un clic la télécharge, l'installe et relance l'appli. Scènes, réglages, musiques et thèmes importés sont conservés (ils sont dans `%APPDATA%\obs-leger`, hors de l'installation).

## Ce qui change

### Publication (GitHub Actions)

- Sur `main`, après réussite des jobs Linux et Windows, l'installateur est construit et publié en version GitHub `v0.1.N` (N = numéro d'exécution du workflow), marquée « latest », avec un nom de fichier stable pour l'installateur.
- Seulement si l'appli a changé depuis la dernière version publiée : `crates/`, `src-tauri/`, `ui/` hors tests, `themes/`, fichiers Cargo et npm. La comparaison se fait avec le commit de la dernière version publiée, pas avec la poussée précédente, car la file d'attente du workflow peut sauter des poussées. Documentation, orchestrateur, outils et page de présentation seuls : pas de version.
- Le numéro `0.1.N` est inscrit dans l'appli à la construction. Une construction locale porte `0.0.0`.
- La construction à la demande avec installateur (`workflow_dispatch`, `bundle`) reste possible et ne publie pas de version.
- Aucun secret n'est ajouté : le jeton du workflow suffit (`contents: write` sur le seul job de publication).

### Recherche

- Une minute après le démarrage, puis toutes les 24 h : lecture de `https://api.github.com/repos/Ninjathune-Human/StreamLight/releases/latest`, sans compte.
- Sans réseau ou sur réponse inattendue : silence, nouvel essai au tour suivant.
- Menu Paramètres : une ligne « Rechercher une mise à jour » (une recherche à la fois, ligne en chargement pendant la recherche). Réponse affichée seulement pour une recherche lancée à la main : version disponible, « StreamLight est à jour (v0.1.N) », ou « Recherche impossible : vérifiez la connexion à Internet. »

### Pastille

Quand la version publiée est plus récente que celle de l'appli :

- un point sur le bouton Paramètres ;
- en tête du menu Paramètres, la ligne « Mettre à jour vers v0.1.N ». Sa place ne change pas selon l'état : seule son libellé change.

### Installation, en un clic

1. Téléchargement de l'installateur de cette version, avec progression.
2. Contrôle de sa taille et de son empreinte SHA-256 publiées par GitHub (`digest` de l'asset). Un écart : rien n'est lancé, un message dit pourquoi.
3. Lancement de l'installateur en mode silencieux, fermeture de l'appli, relance de la nouvelle version.
4. Au redémarrage : « Mise à jour vers v0.1.N installée. »

### Pendant un direct

Tant qu'un direct est en cours (ON AIR), rien n'est téléchargé ni installé : la ligne devient « Mise à jour vers v0.1.N après le direct » et reste inactive. La recherche automatique, elle, continue (une requête par jour).

## Approches

- **Retenue** : la méthode du driver, sans secret : API des versions GitHub, contrôle de taille et d'empreinte, l'appli relance son propre installateur.
- **Écartée** : le module de mise à jour officiel de Tauri. Il signe les mises à jour mais demande une clé privée en secret du dépôt, alors que la construction n'en demande aucun.
- **Écartée** : publier à chaque poussée. Une poussée de documentation proposerait une mise à jour vide, et chaque version coûte une construction d'installateur.

## Contraintes

- L'URL de téléchargement doit commencer par `https://github.com/Ninjathune-Human/StreamLight/releases/download/`.
- Un fichier dont la taille ou l'empreinte diffère est refusé et supprimé.
- Au repos : une requête par jour, rien d'autre.
- `unsafe` uniquement dans `crates/engine/src/preview_gpu.rs`.
- À vérifier dans la documentation avant de coder, sans rien deviner : les options de ligne de commande de l'installateur NSIS produit par Tauri (silencieux, relance), son mode d'installation (par utilisateur ou machine, donc besoin ou non d'une autorisation Windows), la façon d'inscrire la version à la construction, la bibliothèque HTTP et de hachage retenue.
- Si l'installation exige une autorisation Windows, le dire dans le rapport plutôt que de la contourner.

## Tests d'abord

Rust, sous Linux, logique pure :

- lecture et comparaison des numéros (`v0.1.22`, `0.1.22`, illisible) ;
- lecture de la réponse `releases/latest` : installateur présent, complet et sur ce dépôt, sinon refus (asset absent, URL d'un autre dépôt, `digest` absent ou mal formé) ;
- contrôle taille et empreinte ;
- états : à jour, disponible, en direct (bloqué), téléchargement, échec, installée.

Interface, Playwright (bureau et iPad), avec l'API simulée : pastille et ligne en tête du menu, libellé pendant un direct, recherche à la main et ses trois réponses, place des commandes inchangée entre les états.

Workflow : le choix « publier ou non » est un script testable hors GitHub (liste de fichiers changés en entrée).

## Vérification humaine (nouvelle porte)

Sous Windows : installer une version, pousser un changement de l'appli, voir la pastille après « Rechercher une mise à jour », cliquer, constater l'installation silencieuse, la relance, le message, et les scènes et réglages intacts. Pendant un direct : la ligne est inactive.

Note : l'installation actuelle n'a pas ce mécanisme. La première version qui le contient s'installe une fois à la main.

## Laissé à l'implémentation

Dessin du point, textes exacts des erreurs, emplacement du fichier téléchargé, nom des commandes ajoutées au contrat, deux lignes dans le README (français et anglais).
