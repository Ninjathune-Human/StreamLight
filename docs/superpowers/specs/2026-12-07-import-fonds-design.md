# Import de fonds : packs de thème et fichiers libres

Date : 2026-12-07. Demande : « il faut une option d'import », réponse à la question de périmètre : « les deux » (packs de thème et vidéo ou image libre).

## Intention

Ajouter un fond animé à StreamLight sans réinstaller : soit un thème complet reçu en un fichier (Arcade, Nocturne, futurs thèmes), soit une vidéo ou une image que l'utilisateur possède déjà. Aujourd'hui un thème n'arrive qu'avec l'installateur, ou en copiant son dossier à la main dans `%APPDATA%\obs-leger\themes\`.

## Buts, hors périmètre

- But : une seule commande « Importer… », au seul endroit où l'on choisit déjà le thème d'un Fond.
- But : après l'import, le fond est dans la liste et appliqué au Fond sélectionné, sans autre clic.
- Hors périmètre : suppression ou renommage depuis l'interface (le dossier `themes` reste accessible), glisser-déposer d'un fichier sur la fenêtre, téléchargement depuis Internet, génération d'affiche à partir d'une vidéo.
- À éviter : toute écriture hors de `%APPDATA%\obs-leger\themes\`, tout chemin tiré du contenu d'une archive.

## Approches

1. Bouton « Ouvrir le dossier des thèmes », comme pour les musiques. Aucun code de copie, mais l'utilisateur doit connaître la structure d'un thème. Écartée : la demande est une option d'import.
2. Champ de fichier HTML, octets envoyés au moteur par l'IPC. Sans dépendance, mais une vidéo libre peut peser des centaines de Mo. Écartée.
3. Dialogue de fichier natif qui rend un chemin, le traitement se fait en Rust. Retenue. Dépendance pressentie : `tauri-plugin-dialog` (version 2), à vérifier dans sa documentation avant usage, comme toute API.

## Comportement

### Entrée dans l'interface

Menu « Thème : … » (visible quand un calque Fond est sélectionné) : après les thèmes, un filet puis une ligne « Importer… », même gabarit que les autres lignes. Elle ouvre le dialogue natif, filtré sur les extensions acceptées. Pendant le traitement la ligne est en chargement (`aria-busy`, largeur inchangée). En cas de succès : liste rechargée, thème importé appliqué au Fond sélectionné (action existante `setTheme`), menu refermé. En cas d'échec : message dans la surface d'erreur existante, qui dit ce qui ne va pas et quoi faire. Annuler le dialogue ne produit ni message ni changement.

### Types acceptés

| Extension | Traitement |
| --- | --- |
| `.zip` | pack de thème |
| `.mp4` `.webm` `.mov` `.mkv` | vidéo libre |
| `.png` `.jpg` `.jpeg` `.gif` | image libre |

Autre extension : « Ce type de fichier n'est pas pris en charge. Choisissez un pack .zip, une vidéo ou une image. »

### Pack de thème (.zip)

- `theme.json` à la racine de l'archive, ou dans un unique dossier de premier niveau.
- Le manifeste est lu (64 Ko au plus) et validé avec les règles de `load_theme` : schéma 1, identifiant, nom, une boucle par entrée de `CLIPS`, noms de fichiers simples.
- Seuls le manifeste et les fichiers qu'il cite sont extraits. Les noms viennent du manifeste, jamais des entrées de l'archive. Chaque fichier : 8 Mo au plus, contrôlés sur la taille réellement décompressée et pas seulement sur la taille déclarée.
- Extraction dans un dossier temporaire sous `themes`, validation par `load_theme`, puis remplacement de `themes\<id>\`. Un échec ne laisse aucun dossier partiel.
- Un thème de l'utilisateur de même identifiant est remplacé (importer, c'est mettre à jour). Un thème livré de même identifiant est supplanté, comme le fait déjà le catalogue.

### Vidéo ou image libre

- Un thème personnel est créé : identifiant `perso-<nom du fichier réduit en minuscules, chiffres et tirets>` (64 caractères au plus, `perso-fond` si rien ne reste), nom = nom du fichier sans extension (60 caractères au plus).
- Le fichier est copié dans `themes\<id>\` sous un nom sûr (`fond.<extension>`). Le manifeste est généré, toutes les entrées de `CLIPS` pointent vers ce fichier : le fond sert pour toute scène.
- Plafond : 500 Mo par fichier pour un thème personnel. Les thèmes livrés et les packs restent à 8 Mo. La façon de distinguer un thème personnel (champ du manifeste, par exemple) est laissée à l'implémentation.
- Affiche : pour une image de 2 Mo au plus, l'image elle-même. Sinon pas d'affiche : la vignette montre le nom du fond, repli déjà présent dans l'interface. L'affiche devient donc facultative pour un thème personnel.
- Moteur : une vidéo passe par `ffmpeg_source` en boucle, comme les thèmes. Une image passe par `image_source`, étirée au cadre comme le fond vidéo.
- Réimporter un fichier de même nom remplace le thème personnel correspondant.

### Messages d'erreur (voix de l'interface)

- « Ce .zip n'est pas un pack de thème : theme.json est absent. »
- « Pack refusé : <raison de load_theme>. »
- « Fichier trop lourd (<x> Mo). Le maximum est de <n> Mo. »
- « Import impossible : <raison système>. »

## Contrat

- Nouvelle commande `import_background(path)` qui rend le thème importé (même forme que les éléments de `list_themes`). Le contrat passe de 32 à 33 commandes. Le dialogue peut être ouvert côté interface ou côté Rust selon ce que permet le plugin vérifié : la commande, elle, prend un chemin, pour rester testable sous Linux.
- L'API simulée des tests d'interface fournit un import réussi et un import refusé.

## Tests d'abord

Rust, sous Linux, sur des dossiers temporaires :

- pack valide à la racine, pack valide dans un dossier unique : thème installé et chargeable ;
- pack sans `theme.json`, boucle manquante, fichier cité absent, fichier de plus de 8 Mo (déclaré petit mais gros une fois décompressé), nom de fichier avec `..` ou séparateur : refus, aucun dossier laissé ;
- vidéo libre : thème personnel généré et chargeable, identifiant réduit correctement (accents, espaces, nom vide), remplacement à la réimportation ;
- image libre : affiche présente jusqu'à 2 Mo, absente au-delà ;
- fichier libre de plus de 500 Mo : refus (borne injectée pour ne pas écrire 500 Mo en test) ;
- extension inconnue : refus.

Interface, Playwright (bureau et iPad) :

- la ligne « Importer… » est la dernière du menu, sous un filet, cible tactile de 44 px ;
- import réussi : le thème apparaît, il est appliqué au Fond sélectionné, le menu se referme ;
- import refusé : message affiché, rien ne change ;
- annulation : rien ne change.

## Contraintes

- `unsafe` uniquement dans `crates/engine/src/preview_gpu.rs`.
- Dépendances nouvelles limitées au dialogue natif et à la lecture de zip, versions et API vérifiées dans leur documentation.
- Textes en français, identifiants inchangés (`obs-leger`).
- Le code Windows (`crates/engine/src/obs.rs`, `src-tauri`) n'est compilé que par GitHub Actions : la branche image du Fond et l'ouverture du dialogue sont à vérifier sous Windows.

## Vérification humaine (nouvelle porte)

Sous Windows, avec l'installateur : « Importer… » ouvre le dialogue ; `arcade.zip` s'importe et s'applique ; une vidéo .mp4 personnelle s'importe et tourne en boucle ; une image s'affiche plein cadre ; un .zip quelconque est refusé avec son message.

## Laissé à l'implémentation

Nom exact des types et du champ qui marque un thème personnel, découpage en modules, emplacement du dialogue (interface ou Rust), critères `orchestrator/criteria.md` et porte humaine à ajouter à la suite des existants.
