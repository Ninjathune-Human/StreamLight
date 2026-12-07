# Transitions entre scènes : conception

Date : 2026-12-07. Demande de l'utilisateur : « créer des transitions entre scènes, on en créera une première avec un effet de tuile et une autre de briques multicolores comme dans la scène de compte à rebours de stream ».

## Intention

Le passage d'une scène à l'autre n'est plus une coupe sèche : une animation courte couvre l'écran puis découvre la scène suivante. Deux transitions pour commencer : « Tuiles » et « Briques » (le mur de briques multicolores du thème Arcade, qui tombe puis explose).

## Buts, hors périmètre

- But : la transition joue à chaque changement de scène, d'où qu'il vienne (clic sur une vignette, touches 1 à 9, raccourci du Stream Deck).
- But : aucune image de l'ancienne scène après la coupe, aucune image de la nouvelle avant.
- Hors périmètre : fondu enchaîné (il demande un vrai mélange des deux scènes), transition différente par scène, son de transition, import de transitions par l'utilisateur. Le format ci-dessous doit pouvoir les accueillir plus tard.

## Approches

1. **Retenue : volet vidéo avec transparence, coupe sous le volet.** Les deux transitions demandées couvrent tout l'écran à mi-parcours. On joue donc une vidéo avec transparence par-dessus la scène, on change de scène pendant que l'écran est entièrement couvert, la vidéo finit et découvre la nouvelle scène. Aucun mélange d'images n'est nécessaire, et les briques du moteur existent déjà (source vidéo, élément commun à toutes les scènes comme le tchat, visibilité d'un élément).
2. Écartée pour ce lot : les transitions de libobs (`obs-transitions`, dont le « stinger »). C'est la voie classique, mais l'enveloppe Rust utilisée ne les expose pas dans le code actuel : il faudrait des appels directs à libobs, donc du `unsafe` hors du module autorisé. À reprendre si le fondu enchaîné est demandé.
3. Écartée : suite d'images fixes échangées comme le tchat. Trop lent pour 60 images par seconde.

## Format d'une transition

Dossier `transitions/<id>/`, livré avec l'installateur comme les thèmes :

- `transition.json` : `schema` 1, `id`, `name` (`fr`, `en`), `fps`, `duration_ms`, `cut_ms` (instant de la coupe), `video`, `poster`.
- `transition.webm` : VP9 avec couche alpha, 1920 x 1080, 60 images par seconde, sans son. L'écran est entièrement couvert pendant au moins 200 ms autour de `cut_ms`, pour absorber un retard de démarrage de la lecture.
- `poster.png` : image du volet à mi-couverture, pour le menu.

Les deux transitions livrées (`tuiles`, `briques`) sont produites par `tools/transitions/generer.mjs` et contrôlées par `tools/transitions/verifier.mjs` (dimensions, cadence, durée, couche alpha présente, première et dernière images entièrement transparentes, écran entièrement opaque sur la fenêtre de coupe, poids).

## Comportement

- Réglage unique, dans le menu Paramètres : « Transition : Aucune / Tuiles / Briques », avec encoche, à place fixe. Valeur enregistrée dans la configuration. Défaut : Aucune (comportement actuel inchangé tant que l'utilisateur ne choisit rien).
- Au changement de scène avec une transition choisie : le volet démarre ; à `cut_ms` la scène change (même commande qu'aujourd'hui) ; à la fin le volet disparaît.
- Changement de scène demandé pendant une transition : la scène visée devient la dernière demandée ; un seul volet à la fois, pas de file d'attente.
- Scène déjà à l'antenne : rien.
- Fichier de transition absent ou refusé : coupe sèche, une ligne de journal, pas d'erreur bloquante.
- La musique de scène et le compte à rebours suivent la coupe réelle (à `cut_ms`), pas la demande.
- Le tchat à l'antenne reste sous le volet.
- Hors direct, la transition joue aussi dans le Résultat : c'est ainsi qu'on la juge.

## Points à vérifier (documentation et Windows)

- Lecture d'un WebM VP9 avec alpha par la source vidéo de libobs : réglages nécessaires (décodage matériel coupé pour cette source), sans rien deviner. Si l'alpha n'est pas rendu, le dire dans le rapport : repli à étudier (autre conteneur avec alpha).
- Redémarrage de la lecture à chaque transition (réactivation de l'élément, ou autre moyen vérifié) et délai réel de démarrage, pour confirmer la marge de 200 ms.
- Coût : la source est fermée hors transition.

## Tests d'abord

Rust, sous Linux, logique pure et moteur simulé :

- lecture et validation de `transition.json` (schéma, identifiant, bornes de `cut_ms` dans la durée, noms de fichiers simples) ;
- séquence : demande, volet visible, coupe à `cut_ms` (temps simulé), fin, volet masqué ;
- demandes rapprochées : dernière scène demandée retenue, un seul volet ;
- transition « Aucune », fichier absent : coupe immédiate ;
- musique et compte à rebours déclenchés à la coupe.

Interface, Playwright (bureau et iPad) : le réglage dans Paramètres, à place fixe, enregistré et relu ; la vignette de la scène visée devient la scène sélectionnée à la coupe.

## Vérification humaine

Sous Windows : avec « Briques » puis « Tuiles », passer d'une scène à l'autre hors direct et en direct ; le volet est transparent autour des blocs (pas de fond noir), la coupe ne se voit pas, la musique et le compte à rebours partent à la coupe, aucune image perdue en plus.

## Laissé à l'implémentation

Nom des types et des commandes ajoutées au contrat, façon de relancer la lecture, emplacement des transitions de l'utilisateur pour plus tard, critères et porte humaine à la suite des existants.
