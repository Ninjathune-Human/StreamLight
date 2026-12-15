# Taille du texte du tchat à l'antenne

Date : 2026-12-15. Demande de l'utilisateur : « intégrer dans Calques > Tchat la possibilité de modifier la taille des textes ».

## Aujourd'hui

- Le tchat à l'antenne est commun à toutes les scènes (`tchat.json`, `ChatLayerDto`, `crates/engine/src/chat_layer.rs`). Sa ligne dans les calques n'est pas dépliable ; la choisir montre sa boîte sur le Plan pour la placer.
- Le rendu (`crates/chat-render`) fixe ses valeurs pour un canevas de 1080 px de haut, proportionnelles à sa hauteur : texte 26 px, interligne 36 px, emotes 32 px, badges 22 px, marge 16 px, fondu du haut 48 px, rayon 16 px.

## Ce qui change

1. **Réglage** : un facteur de taille du texte, de 75 % à 200 %, par pas de 5 %, 100 % par défaut. Il s'enregistre dans `tchat.json` avec le reste de l'état du tchat ; un `tchat.json` ancien, sans ce champ, se lit à 100 %. Valeur bornée côté cœur.
2. **Rendu** : le facteur multiplie la taille du texte, l'interligne, les emotes et les badges, et eux seuls. La boîte du tchat, sa marge, son fondu, son rayon et sa position ne changent pas : un texte plus grand montre simplement moins de messages. Le rendu reste net (dessiné à la taille exacte, jamais agrandi après coup). Les deux modes du tchat à l'antenne (emotes animées et mode économe pendant le jeu) suivent le même facteur.
3. **Interface** : la ligne Tchat devient dépliable comme Webcam : la choisir la déplie et montre « Taille du texte », un curseur au dessin des réglages de la section Vidéo (libellé à gauche, valeur en % à droite, curseur pleine largeur dessous). Le changement s'applique en direct au Résultat. La ligne garde sa place, son interrupteur, son libellé et sa règle actuelle (on ne la choisit que si le tchat est affiché).
4. **Page de tchat de l'iPad** : non concernée.

## Tests

- Cœur : bornes, pas, valeur par défaut, lecture d'un `tchat.json` sans le champ, enregistrement.
- Rendu : à 150 %, hauteur de ligne et taille d'emote multipliées par 1,5 (à un pixel près), boîte inchangée ; à 100 %, image identique au pixel près à celle d'avant ce lot.
- Interface : la ligne Tchat choisie se déplie et montre le curseur ; une valeur changée appelle la commande et se retrouve au rechargement ; aucun débordement à 1440 x 900, 2560 x 1080, iPad et iPhone ; zone de prise d'au moins 44 px au doigt.

## Hors périmètre

La touche Stream Deck du tchat (plan à valider par l'utilisateur), la page de tchat de l'iPad, la boîte du tchat.
