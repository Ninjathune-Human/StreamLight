# Profils de stream Twitch

Date : 2026-12-10. Demandé par l'utilisateur, plan puis maquette validés (« Ok »).

Maquette de référence : `2026-12-10-profils-stream-maquette-pc.png` (panneau dans l'application) et
`2026-12-10-profils-stream-maquette-etats.png` (menu d'actions, recherche de catégorie, iPhone).
Source de la maquette : `2026-12-10-profils-stream-maquette.mjs`. La maquette fait foi pour la mise en
page ; ce document fait foi pour le comportement.

## Intention

L'utilisateur doit régler pour chaque stream le titre, la catégorie Twitch et les tags. Il ne veut pas
le refaire à chaque fois : il enregistre des profils (ARC Raiders, WoW, Just Chatting…), les crée, les
modifie, les appelle et les supprime. Le titre doit rester modifiable d'un geste, sans ouvrir autre
chose.

## Buts

- Un profil : nom, titre, catégorie Twitch, tags.
- Quatre gestes, chacun d'une seule façon : créer, appeler, modifier, supprimer.
- Appeler un profil règle la chaîne Twitch tout de suite, hors antenne comme en direct.
- Au démarrage du direct, le profil actif est renvoyé à Twitch.
- Le profil actif se lit dans l'en-tête, sans rien ouvrir.

## Hors périmètre

- Langue de diffusion, classification du contenu, contenu sponsorisé, délai : non touchés. La requête
  n'envoie que `title`, `game_id` et `tags`.
- Raccourci Stream Deck par profil, pilotage depuis l'iPad, variables dans les titres.
- Mode d'édition d'un profil sans l'appeler.

## À ne pas faire

- Aucune image Twitch dans le dépôt ni dans l'installateur (jaquettes chargées à l'exécution).
- Aucun bouton Enregistrer.
- Un échec de l'envoi à Twitch ne bloque jamais le démarrage du direct.
- Sans profil, rien ne change pour l'utilisateur : la pastille dit « Twitch connecté » comme
  aujourd'hui.
- Ne pas élargir la politique CSP si une autre voie existe pour afficher les jaquettes (cache local,
  comme les images du tchat).

## API Twitch (vérifiée dans la documentation le 2026-12-10)

- `PATCH https://api.twitch.tv/helix/channels?broadcaster_id=…`, jeton utilisateur avec le droit
  `channel:manage:broadcast`. Corps JSON : `title`, `game_id`, `tags`. Réponse 204.
  - `title` : non vide, 140 caractères au plus.
  - `tags` : 10 au plus, 25 caractères chacun, non vides, sans espace ni caractère spécial. Twitch
    peut en refuser un après examen (AutoMod) : erreur 400.
  - `game_id` : identifiant de catégorie ; `"0"` ou `""` pour l'effacer.
  - 401 si le jeton n'a pas le droit requis.
- `GET https://api.twitch.tv/helix/search/categories?query=…&first=…` : renvoie `id`, `name`,
  `box_art_url`.
- `GET https://api.twitch.tv/helix/channels?broadcaster_id=…` : réglages actuels de la chaîne
  (tranche 2).
- Le droit `channel:manage:broadcast` n'est pas dans `SCOPES` aujourd'hui : il faut l'ajouter, et les
  utilisateurs déjà connectés doivent se reconnecter une fois.

## Pistes étudiées

- **A. Un seul panneau maître-détail (retenue).** La liste des profils en haut, les champs du profil
  actif dessous, modifiables sur place. Deux clics pour changer de profil ou retoucher le titre.
  Contrepartie acceptée par l'utilisateur : pour modifier un profil il faut l'appeler.
- **B. Liste de profils et fiche d'édition séparée.** Écartée : le titre serait modifiable à deux
  endroits (champ rapide et fiche), contraire à la règle « une fonction, une seule façon ».
- **C. Pastille séparée de « Twitch connecté ».** Écartée : un élément de plus dans un en-tête déjà
  plein ; le profil est le réglage de la chaîne Twitch, il prend la place du libellé.

## Comportement

### En-tête
- La pastille `#twitch-etat` affiche le nom du profil actif (point vert conservé, encoche qui pivote),
  tronqué par une ellipse au-delà d'une largeur raisonnable. Sans profil : « Twitch connecté ».
- Largeur ≤ 640 px : point et encoche seuls. **Défaut existant à corriger dans ce lot** : sur iPhone le
  point vert chevauche le titre « StreamLight ». Le titre et la pastille ne doivent jamais se
  recouvrir (réduire le titre, comme dans la maquette).
- Non connecté à Twitch : bouton « Se connecter à Twitch » inchangé.

### Panneau (popover de la pastille, 24 rem, flèche sous la pastille)
1. **Profils** : groupe de boutons radio, un par profil. Un clic appelle le profil. La ligne active
   porte un crayon (renommer sur place, comme une scène) et un menu « … » : Dupliquer, Supprimer en
   deux temps (même mécanisme que pour les scènes). « Nouveau profil » en bas de liste.
2. **Titre** : champ de deux lignes qui grandit avec le texte, compteur « n / 140 », saisie bloquée à
   140. Entrée envoie (pas de retour à la ligne). Envoi aussi à la perte du focus.
3. **Catégorie** : bouton jaquette + nom + encoche, qui ouvre un champ de recherche : requête après
   250 ms de pause, 8 résultats au plus, navigation au clavier, état de chargement, « Aucune
   catégorie » si vide. Choisir un résultat l'enregistre et l'envoie.
4. **Tags** : pastilles avec croix, compteur « n / 10 ». Champ « Ajouter » : Entrée, virgule ou espace
   valident ; les caractères refusés par Twitch ne s'insèrent pas ; 25 caractères au plus ; doublons
   ignorés sans tenir compte de la casse ; champ masqué à 10.
5. **Ligne d'état** (`aria-live="polite"`) : « Envoi… », « Envoyé à Twitch à HH:MM », ou « Non
   envoyé : cause » en clair et en français (tag refusé par Twitch, titre requis, Twitch
   injoignable, reconnexion requise).
6. **Pied** : « Twitch connecté » et « Modifier l'identifiant » (bouton existant, même comportement).

Hauteur de ligne 36 px au pointeur fin, 44 px au pointeur grossier ; pastilles de tag 28 / 32 px.

### Règles
- Chaque modification est enregistrée aussitôt dans le profil actif, puis envoyée à Twitch.
- Le profil garde son dernier titre.
- Nouveau profil : nommé « Nouveau profil » en mode renommage, il devient actif. Tant que le titre est
  vide rien n'est envoyé et l'état dit « Titre requis ».
- Dupliquer : copie nommée « <nom> copie », qui ne devient pas active.
- Supprimer le profil actif : plus aucun profil actif, la chaîne Twitch n'est pas modifiée.
- Démarrage du direct : envoi du profil actif d'abord, sans attendre la réponse pour démarrer.
- Jeton sans le droit requis (401) : état « Reconnexion requise » avec une action « Se reconnecter »
  qui lance la connexion existante.

### Données
- `profils.json` dans le dossier de configuration : profil actif et liste des profils (identifiant
  stable, nom, titre, catégorie avec identifiant, nom et adresse de jaquette, tags).
- Validation dans `studio_core` (pure, testée) : titre, tags, nombre de tags.

## Tranches

1. **Tranche 1 (une version)** : tout ce qui précède.
2. **Tranche 2 (une version)** : « Nouveau profil » prérempli avec les réglages actuels de la chaîne ;
   nouvel essai automatique quand Twitch était injoignable (au retour du réseau et à la reconnexion).

## Laissé à l'implémentation

- Nom et nombre des commandes, mise à jour du contrat et de son test de comptage.
- Voie d'affichage des jaquettes (cache local de préférence).
- Détection du droit manquant (validation du jeton ou 401 à l'envoi).
- Textes d'erreur, tant qu'ils nomment la cause.

## Tests attendus

- `studio_core` : validation du titre et des tags (limites, caractères, doublons).
- `twitch` : les trois appels contre un serveur HTTP simulé, dont 204, 400 (tag refusé), 401.
- `app` : persistance, profil actif, envoi à l'appel et au démarrage du direct, échec non bloquant.
- Interface (Playwright, PC, iPad, iPhone) : les quatre gestes, compteur, règles des tags, clavier,
  état d'erreur, aucun débordement avec un nom de profil long, aucun recouvrement du titre par la
  pastille sur iPhone, panneau entièrement dans la fenêtre.
- Captures PC et iPhone : panneau au repos, menu d'actions, recherche de catégorie, état d'erreur,
  état sans profil.

## Vérification humaine (Windows, compte Twitch réel)

1. Reconnexion à Twitch demandée une fois, puis plus.
2. Créer trois profils, en appeler un : le tableau de bord Twitch montre titre, catégorie et tags.
3. Retoucher le titre : Twitch suit ; au lancement suivant le profil a gardé ce titre.
4. Un tag avec accent (« Français ») est-il accepté par Twitch ?
5. Démarrer le direct après avoir changé le titre sur le site Twitch : le profil actif le remplace.
6. Réseau coupé : le direct démarre quand même, l'état dit pourquoi l'envoi a échoué.
