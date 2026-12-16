# Transition « Glissement » : les éléments glissent au lieu de recouvrir l'écran

Date : 2026-12-16. Approuvé par l'utilisateur (« oui »). À réaliser après le lot Faisceau (docs/superpowers/specs/2026-12-16-theme-shader-faisceau-design.md), qui touche les mêmes fichiers.

## Intention

Passer de la scène « Jeu » à « Jeu + webcam » (et l'inverse) sans masquer le jeu : le jeu reste à l'écran, seule la webcam entre en glissant jusqu'à sa place, ou sort en glissant. Les transitions existantes (briques, tuiles, Faisceau) recouvrent tout l'écran et cachent le jeu une seconde.

## Comportement

Transition `glissement`, nom affiché « Glissement », choisie comme les autres dans la ligne Transition de la scène d'arrivée (même menu, même place ; le modèle « transition portée par la scène d'arrivée » ne change pas).

Au passage de la scène A (à l'antenne) à la scène B :

1. Sortie, dans A, 250 ms, accélération (cubique entrante) : les éléments Écran et Webcam de A qui n'existent pas dans B glissent hors du cadre par le bord le plus proche de leur centre. Si aucun élément ne sort, cette phase est sautée.
2. Coupe vers B.
3. Entrée, dans B, 350 ms, décélération (cubique sortante) :
   - un élément Écran ou Webcam présent dans A et dans B part de sa position et de sa taille dans A et va vers celles de B (morphing) ;
   - un élément Écran ou Webcam présent seulement dans B entre par le bord le plus proche de son centre, depuis l'extérieur du cadre.
4. Les autres éléments (textes, compte à rebours, fond, musique, alerte) changent à la coupe, sans animation. Le tchat, commun à toutes les scènes, ne bouge pas.

Correspondance entre A et B : par type d'élément (le premier Écran de A avec le premier Écran de B, la première Webcam avec la première Webcam). Le miroir de la webcam est conservé pendant le mouvement. Un élément masqué compte comme absent.

Une nouvelle demande de scène pendant un glissement suit la règle actuelle du séquenceur (nouvelle cible, pas de file d'attente) : l'animation repart de la position affichée à cet instant, jamais d'un saut.

En fin d'animation, chaque élément est exactement à la position enregistrée de sa scène (aucune dérive) ; la scène quittée retrouve ses positions enregistrées pour son prochain passage.

## Contraintes

- Pas de vidéo ni de fichier : la transition est intégrée au code (pas de dossier dans `transitions/`), mais apparaît dans la même liste que les autres, avec une affiche simple générée sans ressource tierce, ou une icône existante de l'interface.
- Mouvement par mises à jour de la transformation des éléments (fonctions déjà utilisées dans obs.rs : `set_transform_info`, `place`), cadencées par le tick existant de 20 ms (`tick_transitions`) ; aucun `unsafe` nouveau.
- La logique (phases, temps, positions intermédiaires, bord le plus proche, correspondance des éléments, reprise en cours de mouvement) est pure, dans `crates/core`, testée sans libobs.
- Coût négligeable : quelques transformations par tick, rien par image.

## Vérification

- Tests Rust : correspondance par type, bord le plus proche, phase de sortie sautée quand rien ne sort, positions de début et de fin exactes, courbes, reprise depuis la position affichée, éléments masqués ignorés, miroir conservé.
- Test de l'interface (Playwright) : « Glissement » présent dans le menu Transition et enregistré sur la scène.
- CI complète verte, release publiée.
- À tester par l'utilisateur sous Windows : Jeu vers Jeu + webcam (la webcam entre), retour (la webcam sort, puis coupe), double appui rapide sur deux touches Stream Deck.
