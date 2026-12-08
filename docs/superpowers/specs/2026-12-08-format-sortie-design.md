# Format de la sortie vidéo : 4/3, 16/9, 21/9

Date : 2026-12-08. Demande de l'utilisateur : « la sortie vidéo doit me proposer un choix de ratio, le standard, 4/3, 16/9 et 21/9, la taille de mon moniteur ».

## Intention

Choisir le format de l'image diffusée. L'utilisateur joue sur un écran 21/9 : en 16/9, sa capture d'écran est soit réduite avec des bandes, soit rognée. En 21/9, elle remplit l'image.

## Buts, hors périmètre

- But : trois formats, 4/3, 16/9 (celui d'aujourd'hui, par défaut) et 21/9.
- But : changer de format ne détruit pas la mise en page des scènes.
- Hors périmètre : résolution libre, formats verticaux, format différent par scène, choix du débit (il reste celui d'aujourd'hui, à signaler s'il devient insuffisant en 21/9).

## Approches

1. **Retenue : la hauteur reste 1080, la largeur change.** 4/3 : 1440 x 1080. 16/9 : 1920 x 1080. 21/9 : 2560 x 1080. Les positions des éléments sont déjà enregistrées en fractions du cadre : elles suivent le nouveau cadre sans conversion.
2. Écartée : largeur fixe de 1920 et hauteur variable. Le 21/9 tomberait à 1920 x 816, moins net pour une capture d'écran large.
3. Écartée : résolution saisie librement. Plus de réglages et de cas à tester que demandé.

## Comportement

- Menu Paramètres : « Format : 4/3 / 16/9 / 21/9 », avec encoche, à place fixe, enregistré dans la configuration.
- Changement possible seulement hors direct : pendant un direct la ligne est inactive et dit pourquoi. Le moteur vidéo est reconfiguré, l'aperçu natif, le Plan, les vignettes et le cadre du Résultat prennent le nouveau format.
- Éléments d'une scène : mêmes fractions du cadre. Un élément plein cadre reste plein cadre. Le contenu garde ses proportions dans sa boîte, comme aujourd'hui (pas d'image étirée) :
  - capture d'écran : ajustée dans sa boîte ; en 21/9 un écran 21/9 la remplit ;
  - webcam : ajustée dans sa boîte, sans déformation ;
  - fond de thème (vidéo 16/9) : couvre tout le cadre en rognant ce qui dépasse, centré, sans bandes ;
  - tchat à l'antenne, textes, compte à rebours : mêmes fractions, taille de texte recalculée sur la hauteur de la boîte.
- Transitions (lot à venir) : le volet couvre tout le cadre quel que soit le format, par le même principe que le fond.
- Twitch : à vérifier dans sa documentation que 2560 x 1080 et 1440 x 1080 à 60 images par seconde sont acceptés à l'ingestion, et ce que devient l'image côté spectateur. Si un format est refusé ou dégradé, le dire dans le rapport et proposer la résolution la plus proche acceptée plutôt que de livrer un réglage qui casse le direct.

## Contraintes

- `unsafe` uniquement dans `crates/engine/src/preview_gpu.rs`.
- Une configuration existante sans ce réglage vaut 16/9 : rien ne change pour qui ne touche à rien.
- Les valeurs en dur de 1920 x 1080 (moteur, tchat à l'antenne, vignettes, Plan, aperçu) passent par une seule source : le format choisi.

## Tests d'abord

Rust, sous Linux : dimensions par format ; lecture d'une configuration ancienne ; refus du changement pendant un direct ; conversion des fractions en pixels pour les trois formats ; calcul « couvrir » du fond et « ajuster » des captures ; rendu du tchat aux trois largeurs ; moteur simulé reconfiguré puis scènes reconstruites.

Interface, Playwright (bureau et iPad) : le réglage dans Paramètres, à place fixe, inactif en direct ; Plan, vignettes et cadre du Résultat au bon format pour chacun des trois ; aucun débordement.

## Vérification humaine

Sous Windows, écran 21/9 : en 21/9 la capture d'écran remplit l'image du Résultat sans bandes ni rognage ; les scènes gardent leur mise en page dans les trois formats ; un direct de quelques minutes passe sur Twitch dans chaque format, image correcte côté spectateur ; retour en 16/9 identique à avant.

## Laissé à l'implémentation

Façon de reconfigurer la vidéo du moteur (documentation de libobs et de son enveloppe à vérifier), nom du réglage et des commandes, critères et porte humaine à la suite des existants.
