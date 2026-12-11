# Alerte de sub : animation de remerciement

Date : 2026-12-11. Demandée par l'utilisateur, animation et son validés (« Ok ») sur la version 2.

Référence, à côté de ce document :
- `2026-12-11-alerte-sub-animation.html` : l'animation, `rendu(t, apercu, nom, ligne)` sur une grille de
  240 x 135 gros pixels. Elle fait foi pour chaque image.
- `2026-12-11-alerte-sub-son.py` : la bande son, synthétisée, calée sur la même chronologie.
- `2026-12-11-alerte-sub-planche.png` : huit images clés.

## Intention

Quand quelqu'un s'abonne à la chaîne, remercier à l'antenne par une animation festive en pixel art, dans
la famille du thème Arcade et de la transition Briques : le pseudo en évidence, « MERCI ! », cotillons,
briques qui explosent, et un son « pop, fun et drôle ».

## L'animation validée (6,9 s)

1. Un mur de briques multicolores tombe et s'assemble (0 à 0,40 s).
2. Une balle le casse à 0,85 s ; derrière, le cartouche avec le pseudo et une mention.
3. Les éclats écrivent « MERCI ! » (1,55 s), les lettres sautillent ; cotillons, guirlande, étincelles.
4. Le héros du thème Arcade bondit (4,40 s), s'agrippe au « I » (4,80 s), le titre cède (5,25 s) et
   s'écrase sur le cartouche dans un nuage (5,61 s) ; le héros ressort sonné et tombe hors champ.

L'utilisateur a refusé que les briques reviennent à la fin : ne pas réintroduire cette idée.

## Principe technique

- **Couche vidéo** : tout sauf le cartouche et le pseudo, sur fond transparent. WebM VP9 avec alpha,
  1920 x 1080, 60 i/s, plus une piste audio. Jouée par une source `ffmpeg_source` partagée, comme les
  transitions.
- **Couche pseudo** : le cartouche, le pseudo et la mention, dessinés à l'exécution par StreamLight dans
  une image, placée SOUS la couche vidéo. Elle est fixe : pas d'animation à l'exécution.
- La vidéo cache la pose et le retrait de la couche pseudo : le mur couvre entièrement le cartouche de
  0,40 à 0,81 s, le nuage de 5,65 à 6,05 s (temps de la vidéo, mesurés sur la page de référence).
- Instants de l'horloge de StreamLight, choisis pour tolérer jusqu'à 0,28 s de retard au démarrage de
  la vidéo : pose du pseudo à **750 ms**, retrait à **5970 ms**, fin à 6900 ms. Ils vont dans le
  manifeste de l'alerte, pas en dur.

## Buts

- Tranche 1 : l'alerte jouable par un bouton « Tester », avec un pseudo fictif, hors antenne comme en
  direct.
- Tranche 2 : déclenchement par les événements Twitch, trois mentions : `NOUVEAU SUB`,
  `RESUB n MOIS`, `n SUBS OFFERTS`.
- Une file d'attente : les alertes se suivent, jamais deux à la fois.

## Hors périmètre

- Autres alertes (follow, bits, raid), message du resub, choix d'animation, réglage de volume séparé,
  import d'alertes personnelles.
- Animation de la couche pseudo à l'exécution.

## À ne pas faire

- Aucun `unsafe` hors de `crates/engine/src/preview_gpu.rs`.
- Aucune police ni image tierce : les lettres 5 x 7 sont la table `L` de la page de référence, le
  héros est celui du thème Arcade (original).
- Le seul son ajouté au dépôt est celui produit par le script de référence. La règle sur le fichier de
  musique de l'utilisateur (hors dépôt) ne change pas.
- Une panne Twitch ou un droit manquant ne doit ni arrêter le tchat ni empêcher le direct.

## Fabrication de l'alerte (outil, sur le modèle de `tools/transitions`)

- `tools/alertes/` : la page de référence (copiée telle quelle, appelée avec `apercu = false`), le script
  du son, un générateur et un vérificateur. Sortie : `alertes/sub/alerte.webm`, `poster.png`,
  `alerte.json`.
- `alerte.json` : durée, `name_on_ms`, `name_off_ms`, rectangle du cartouche sur la grille
  (x 30, y 40, 180 x 45), taille de la grille (240 x 135).
- Vérificateur, sur le fichier encodé : durée ; piste audio présente ; alpha plein (≥ 250) sur tout le
  rectangle du cartouche de 0,45 à 0,80 s et de 5,72 à 6,00 s ; première et dernière images entièrement
  transparentes.

## Couche pseudo

- Dessin identique à `cartouche(nom, ligne)` de la page : fond `#17102b`, filet `#8a3dff`, pseudo
  `#ffe83a` ombré `#ff7a1a`, mention `#29e6ff`.
- Pseudo en capitales. Taille : 3 gros pixels par point jusqu'à 9 caractères, 2 jusqu'à 14, 1 au-delà
  (25 au plus). Centré.
- Caractères de la table : A à Z, 0 à 9, `_`, `!`, espace. Si le nom d'affichage en contient d'autres,
  prendre l'identifiant (login) ; un caractère encore inconnu est omis.
- L'alerte occupe un cadre 16/9 contenu et centré dans la sortie (jamais rogné, à la différence des
  transitions) : 1920 x 1080 en 16/9 et en 21/9, 1440 x 810 en 4/3. Un gros pixel vaut donc 8 ou 6
  pixels réels : l'image du pseudo est produite directement à cette taille, sans mise à l'échelle.
- Ordre des couches : contenu de la scène, tchat, pseudo, vidéo de l'alerte, transition. Présente
  dans toutes les scènes.

## Séquenceur (`studio_core`, pur, testé, sur le modèle de `transition.rs`)

- Entrées : déclenchement (pseudo, mention), tic d'horloge. Sorties : démarrer la vidéo, poser le
  pseudo, retirer le pseudo, fin.
- File d'attente (20 au plus, les suivantes sont abandonnées) ; 300 ms entre deux alertes.
- Interrupteur coupé : les déclenchements sont ignorés, l'alerte en cours se termine.

## Interface

- Une ligne « Alerte de sub » dans la liste des calques de la fiche de scène, sous « Tchat », même
  grille : icône, nom, mention « toutes les scènes », pastille « Tester », interrupteur. Active par
  défaut.
- « Tester » joue l'alerte avec le pseudo `PSEUDO_TEST` et la mention `NOUVEAU SUB`.
- État mémorisé avec les autres réglages.

## Son

- Dans la piste audio du WebM (Opus), il part donc à l'antenne avec la vidéo.
- Écoute par le streamer : si libobs-wrapper expose sans `unsafe` l'écoute d'une source (monitoring),
  l'activer pour cette source ; sinon ne rien faire et le dire dans le rapport.

## Twitch (tranche 2)

- Droit `channel:read:subscriptions` à ajouter à `SCOPES`. À livrer dans la même version que le droit
  des profils si elle n'est pas encore testée par l'utilisateur, pour une seule reconnexion.
- Abonnements EventSub sur la session WebSocket existante : `channel.subscribe`,
  `channel.subscription.message`, `channel.subscription.gift` (version 1, condition
  `broadcaster_user_id`). Relire la documentation pour les champs exacts avant d'écrire l'analyse.
- Règles : `channel.subscribe` avec `is_gift` vrai est ignoré (l'offrant est remercié une fois par
  `channel.subscription.gift`, avec le total) ; offrant anonyme : pseudo `ANONYME` ;
  `channel.subscription.message` donne `RESUB n MOIS` avec le cumul.
- Droit manquant : pas d'alerte, état « reconnexion requise » dans la ligne du calque, tchat intact.

## Tranches

1. **Tranche 1 (une version)** : outil de fabrication, fichiers de l'alerte, couche pseudo, séquenceur,
   moteur, ligne de calque et bouton « Tester ».
2. **Tranche 2 (une version)** : événements Twitch, mentions, file d'attente en conditions réelles.

## Tests attendus

- `studio_core` : séquenceur (instants, file, interrupteur), règle de taille, repli sur l'identifiant.
- Rendu du pseudo : dimensions, capitales, centrage, comparaison avec une image de référence tirée de
  la page pour trois longueurs (9, 14, 25 caractères).
- `twitch` : analyse des trois événements sur les exemples de la documentation, cadeau anonyme, cadeau
  dédoublonné.
- `app` avec `FakeEngine` : déclenchement, ordre des couches, interrupteur.
- Interface : ligne de calque alignée sur la grille, « Tester », état « reconnexion requise ».
- Vérificateur de l'alerte dans la CI.

## Vérification humaine (Windows)

1. « Tester » hors antenne : l'animation joue dans Résultat, le pseudo n'apparaît qu'une fois le mur
   en place et disparaît dans le nuage, sans saut visible.
2. En direct : le son s'entend sur le stream ; dire s'il s'entend aussi dans le casque.
3. Formats 4/3 et 21/9 : l'alerte est entière et centrée, le pseudo tombe juste dans le cartouche.
4. Trois « Tester » de suite : les alertes s'enchaînent.
5. Au premier vrai sub : pseudo et mention corrects.
