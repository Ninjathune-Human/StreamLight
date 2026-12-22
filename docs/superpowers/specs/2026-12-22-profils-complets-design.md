# Profils complets : passer d'un jeu à l'autre en une seule action

Date : 22 décembre 2026.

## Intention

Demande de l'utilisateur :

> Permettre de faire des templates pour pouvoir passer d'un stream ARC Raiders à un stream WoW en changeant tous les paramètres en une seule action (sélection de jeu, scènes, webcam, avatar, musiques, textes…).

Aujourd'hui, un profil « Session Stream » (`profils.json`) ne porte que le titre, la catégorie et les tags Twitch. Tout le reste est commun et enregistré à part. Changer de jeu oblige donc à tout refaire à la main.

## Décisions de l'utilisateur

- **Profil complet** : chaque profil a son propre jeu de scènes, sa webcam, son tchat, ses alertes et son enchaînement de thèmes. Les scènes ne sont pas partagées entre profils. C'est le choix 1 sur 2 ; l'autre gardait des scènes communes, chaque profil ne remplaçant que quelques éléments.
- **Changement de profil hors direct seulement**. C'est le choix 1 sur 2 ; l'autre permettait de changer pendant le direct.
- **Ma proposition, que l'utilisateur n'a pas contestée** : ce qui suit le profil, ce qui reste commun, et le fonctionnement du panneau décrits plus bas.

## Objectifs

1. Choisir un profil dans le panneau Session Stream applique tout d'un coup : catégorie, titre et tags Twitch, scènes (calques, textes, fonds et thèmes, musiques, transitions, raccourcis clavier, avatar), webcam et ses réglages d'image, tchat à l'antenne, alerte de sub, enchaînement des thèmes.
2. Aucune perte au passage à cette version.
3. Une touche Stream Deck ou un raccourci clavier qui vise une scène continue de marcher dans un profil obtenu par duplication.
4. Pas de redémarrage de l'application pour changer de profil.

## Non-objectifs

- Changer de profil pendant le direct.
- Un personnage d'avatar différent par profil. La page avatar est extérieure à StreamLight, qui capture la fenêtre « StreamLight Avatar ». Le profil porte seulement la présence et la place du calque Avatar dans chaque scène.
- Des niveaux de mixeur par profil.
- Export, import ou partage de profils entre machines.
- Des scènes partagées entre profils.
- Changer l'envoi à Twitch. Comme aujourd'hui, choisir un profil envoie aussitôt son titre, sa catégorie et ses tags (`select_profile` puis `push_profile`), et le profil actif repart au démarrage du direct.

## Anti-objectifs (échec même si « ça marche »)

- Un changement à moitié fait, qui mélange les réglages de deux profils.
- Une retouche perdue, ou enregistrée dans un autre profil que le profil actif.
- Un changement de profil possible par erreur pendant le direct.

## Ce qui suit le profil, ce qui reste commun

Aujourd'hui, tous ces fichiers sont rangés à côté de `scenes.json`, dans le dossier de données (`persist::default_scenes_path`).

**Par profil**, dans `profils/<id>/` :
- `scenes.json` : scènes, calques, textes, fonds, musiques par scène, transitions, raccourcis clavier, avatar ;
- `webcam.json` : caméra choisie ;
- `image-webcam.json` : luminosité, contraste, balance des blancs, teinte ;
- `tchat.json` : tchat à l'antenne, place, taille, taille du texte ;
- `alertes.json` : alerte de sub activée ;
- `enchainement.json` : enchaînement des thèmes.

Le nom, le titre, la catégorie et les tags restent dans `profils.json`, comme aujourd'hui.

**Commun**, à la racine du dossier de données :
- configuration et jetons Twitch ;
- `profils.json` ;
- `audio.json` : micro, sortie Vocal, niveaux et coupures du mixeur, volume de la musique ;
- `sortie.json` : format de sortie ;
- `preview_window.json` ;
- `pause.json` ;
- `musiques/`, `themes/` (thèmes importés) et `cache/` ;
- `raccourcis/` (dossier Stream Deck), régénéré pour le profil actif.

Les musiques et les thèmes sont désignés par leur nom dans les scènes. Ils restent dans le fond commun et ne sont jamais copiés.

## Comportement

### Toujours un profil actif

Avec cette version, il y a toujours exactement un profil actif. Le panneau ne connaît plus l'état « aucun profil » : la légende `#pf-vide` disparaît.

### Passage à cette version (migration, une seule fois)

- **Des profils existent** : chacun reçoit une copie des six fichiers par profil actuels. Le profil marqué actif le reste ; s'il n'y en a pas, c'est le premier de la liste.
- **Aucun profil n'existe** : un profil « Mon profil » est créé avec ces fichiers et devient actif. Ses champs Twitch sont vides.
- **Fichier absent** : on copie ce qui existe ; un fichier absent garde son comportement par défaut actuel.
- **Originaux** : les fichiers de la racine sont laissés intacts et ne sont plus lus. Revenir à la version précédente reste donc possible.
- **Une migration interrompue** (coupure de courant…) est reprise ou refaite au lancement suivant, sans doublon ni perte.

### Panneau Session Stream

La liste des profils, la pastille d'en-tête « Session Stream · catégorie » et l'édition du titre, de la catégorie et des tags du profil actif restent les mêmes.

- **Choisir un autre profil dans la liste** change de profil (voir plus bas).
- **En direct** : les autres profils de la liste sont désactivés (`aria-disabled`), avec l'infobulle « Changement de profil hors direct ». Le titre, la catégorie et les tags du profil actif restent modifiables, comme aujourd'hui. Côté cœur, une demande de changement pendant le direct est refusée (code `profil_en_direct`).
- **« Nouveau profil »** crée un profil de départ :
  - les scènes livrées d'une première installation ;
  - les réglages par profil à leur valeur par défaut ;
  - des champs Twitch préremplis depuis la chaîne, comme aujourd'hui (`prefill_from_channel`).

  Ce n'est pas une copie : la copie est le rôle de « Dupliquer ». Comme aujourd'hui, hors direct, le nouveau profil devient actif : c'est un changement de profil complet. En direct, il est créé sans devenir actif et n'est pas envoyé à Twitch.
- **« Dupliquer »** copie le profil choisi en entier : champs Twitch et dossier. Comme aujourd'hui, la copie ne devient pas active.
  - Les scènes gardent leurs identifiants. Les touches Stream Deck et les raccourcis clavier qui les visent marchent donc dans les deux profils.
  - Une scène créée ensuite reçoit un identifiant aléatoire (`persist::new_scene_id`), unique en pratique entre profils.
- **« Supprimer »** :
  - est refusé pour le profil actif : bouton désactivé, avec l'infobulle « Choisis un autre profil avant de supprimer celui-ci » ;
  - pour un autre profil, il supprime aussi son dossier.
- **Renommer** : comme aujourd'hui.
- **Créer, dupliquer, renommer ou supprimer** un profil qui n'est pas actif reste permis en direct, puisque rien ne change à l'antenne.

### Changer de profil (hors direct)

1. Les réglages du profil cible sont chargés et appliqués :
   - scènes et calques, rendus dans Plan et Résultat ;
   - caméra et réglages d'image ;
   - tchat à l'antenne ;
   - alerte de sub ;
   - enchaînement des thèmes ;
   - musiques des scènes ;
   - textes.
2. Les raccourcis clavier globaux sont réenregistrés à partir des scènes du profil cible, et le dossier Stream Deck `raccourcis/` est régénéré.
3. **Scène affichée après le changement** : celle qui a le même identifiant que la scène affichée avant, si elle existe dans le profil cible ; sinon la première scène du profil cible.
4. Le profil cible devient le profil actif dans `profils.json`, et son titre, sa catégorie et ses tags partent à Twitch comme aujourd'hui.
5. Le changement se fait sans redémarrer l'application. Pendant le chargement, le panneau montre l'attente (`aria-busy`) et la liste ne réagit pas à un second choix.

**Fichier illisible dans le profil cible** : ce fichier suit le repli actuel (avertissement, valeurs par défaut). Jamais une valeur du profil précédent.

**Échec avant que le profil cible soit appliqué** (dossier introuvable, par exemple) : on reste sur le profil précédent, intact, avec un message d'erreur.

**Après le changement**, toute retouche (scène, calque, texte, webcam, tchat, alerte, enchaînement) s'enregistre dans le dossier du profil actif, et seulement là.

**Touche Stream Deck ou adresse `streamlight://scene/<id>`** qui vise une scène absente du profil actif : ignorée, comme aujourd'hui pour une scène inconnue (journal).

## Approches considérées

1. **Retenue : un dossier par profil.** StreamLight lit et écrit les six fichiers dans le dossier du profil actif. Changer de profil revient à recharger depuis un autre dossier. Chaque réglage garde son code d'enregistrement actuel, déjà éprouvé.
2. **Un seul fichier `profils.json` contenant tout.** Écartée : il faudrait réécrire l'enregistrement de chaque réglage, avec un fort risque de régression.
3. **Copier les fichiers du profil choisi par-dessus ceux de la racine.** Écartée : une retouche peut se perdre si la copie retour échoue, et deux exemplaires coexistent.

## Laissé au constructeur

- Comment séparer, dans le code, le dossier de données commun et le dossier du profil actif (aujourd'hui tout dérive de `scenes_path.with_file_name`).
- Comment recharger au changement : reconstruire le cœur sur le même moteur, ou recharger chaque réglage en place. Contraintes : pas de redémarrage, pas de mélange, et le profil précédent reste intact tant que le cible n'est pas appliqué.
- Le format des commandes. `src-tauri/src/commands.rs` garde exactement 60 commandes ; une nouvelle commande va dans un module à part.

## Tests

Écrits avant le code et vus en rouge.

**Tests existants touchés**, à adapter seulement avec l'accord de l'utilisateur :
- ceux qui suppriment le profil actif ;
- ceux de l'état « aucun profil » (`#pf-vide`) ;
- ceux du contenu de « Nouveau profil » ;
- ceux qui choisissent un profil pendant le direct ;
- ceux qui lisent ou écrivent les fichiers par profil (`scenes.json`, `webcam.json`, `image-webcam.json`, `tchat.json`, `alertes.json`, `enchainement.json`) à la racine du dossier de données.

**Rust (cœur et application) :**
- migration avec profils : chacun reçoit les six fichiers, l'actif est conservé, les originaux restent intacts ;
- migration sans profil : « Mon profil » est créé ;
- migration reprise après interruption, sans doublon ;
- changement de profil : scènes, webcam, image, tchat, alerte et enchaînement viennent du profil cible, et rien du précédent ;
- retouche après changement : écrite dans le dossier du profil actif seulement ;
- « Dupliquer » : dossier copié, identifiants de scène conservés ;
- « Nouveau profil » : scènes livrées et réglages par défaut ;
- suppression du profil actif refusée ; suppression d'un autre profil : dossier supprimé ;
- changement pendant le direct refusé (`profil_en_direct`) ;
- scène affichée après changement : même identifiant si présent, sinon la première ;
- raccourcis globaux réenregistrés depuis le profil cible ;
- dossier Stream Deck régénéré.

**Playwright (mock) :**
- le choix d'un profil change les scènes affichées (noms et vignettes) et les réglages de webcam ;
- en direct, les autres profils sont désactivés avec l'infobulle, et le titre reste modifiable ;
- « Supprimer » est désactivé pour le profil actif ;
- pas de légende « aucun profil ».
