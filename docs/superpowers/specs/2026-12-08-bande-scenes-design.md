# Bande des scènes : « mur de contrôle »

Date : 2026-12-08. Demande de l'utilisateur : « le menu des scènes n'est pas sexy, améliore-le ». Deux pistes lui ont été montrées (`2026-12-08-bande-scenes-maquette.png`) ; il a répondu « oui » à la recommandation, la piste A.

Références : l'image de la maquette (piste A, rangée du haut) et sa source `2026-12-08-bande-scenes-maquette.html` (les images et la police y sont appelées par des chemins locaux : elle sert pour les mesures et les styles, pas pour être ouverte telle quelle).

## Intention

Chaque scène devient un petit moniteur de régie : l'image est l'élément principal, la scène choisie se repère de loin, et le contenu de la scène se lit d'un coup d'oeil.

## Ce qui change

- **Le moniteur** : un seul objet, coins de 8 px, fond « puits », filet intérieur de 1 px. De haut en bas : un témoin de 4 px, l'image au format de la sortie, un socle (touche, nom, pictogrammes).
- **Taille** : plus grand qu'aujourd'hui (226 px de large dans la maquette pour six scènes). La largeur se calcule sur la place disponible entre un minimum et un maximum ; en dessous du minimum la bande défile à l'horizontale, avec accroche sur les moniteurs.
- **Socle** : touche carrée de 22 px (chiffre de la touche du clavier), nom en 14 px graisse 600, puis à droite les pictogrammes du contenu, 14 px : musique, compte à rebours, tchat à l'antenne (quand il est activé). Le nom se tronque par des points de suspension, les pictogrammes ne se tronquent pas.
- **Scène choisie** : liseré de 2 px rouge antenne, témoin rouge, touche rouge à chiffre blanc, nom en rouge de texte (teinte éclaircie qui tient 4,5:1, celle de la retouche « nom en rouge ») et en gras, pictogrammes de la même teinte, image à pleine opacité.
- **Autres scènes** : image à 72 % d'opacité, témoin couleur filet, textes en gris doux. Au survol et au focus : image à pleine opacité, liseré violet d'accent d'un seul rayon. Aucun changement de taille entre les états.
- **Scènes sans fond** (Jeu, Webcam) : dessin « plan » sur trame de points (fond #1c1e21, points #34383d au pas de 12 px), blocs au trait de 1 px. La règle de la deuxième série de retouches s'applique : un bloc plein cadre n'a ni contour ni rayon propres.
- **Scènes avec fond** : l'affiche du thème en plein cadre, comme aujourd'hui, les blocs de texte et de compte à rebours restant dessinés par-dessus.

## Ce qui ne change pas

- Clic : afficher la scène. Touches 1 à 9. Tirer une vignette hors de la bande : glisser vers le Stream Deck, avec la même icône qu'aujourd'hui.
- L'ordre des scènes, leur nombre, leur contenu. Aucun bouton ajouté.
- La bande reste à sa place, en bas, alignée à gauche.

## Contraintes

- Une seule graisse de plus que le texte courant dans le socle ; chiffres tabulaires pour la touche.
- Cibles tactiles de 44 px au moins (le moniteur entier est la cible).
- Bureau, iPad (portrait et paysage) et iPhone : pas de débordement, défilement horizontal au doigt et au stylet sans déclencher le glisser vers le Stream Deck.
- `prefers-reduced-motion` respecté ; aucune animation décorative.
- La vignette suit le format de sortie quand le lot « format » sera en place (16/9 aujourd'hui).

## Tests d'abord

Playwright (bureau, iPad, iPhone) :

- structure d'un moniteur (témoin, image, socle), tailles et rayons calculés ;
- scène choisie : couleurs calculées du liseré, du témoin, de la touche et du nom, une seule scène dans cet état, aucune différence de boîte avec les autres ;
- pictogrammes selon le contenu : musique, compte à rebours, tchat activé ou non ;
- nom long tronqué, pictogrammes entiers ;
- bande plus étroite que ses moniteurs : défilement horizontal, pas de débordement de page ;
- clic, touches 1 à 9 et glisser hors de la bande toujours fonctionnels ;
- captures de référence de la bande régénérées, comparées à la maquette.

## Vérification humaine

Sous Windows, à 100 %, 125 % et 150 % : la bande ressemble à la piste A de la maquette ; la scène choisie se repère d'un coup d'oeil ; le glisser vers le Stream Deck marche toujours.

## Laissé à l'implémentation

Bornes exactes de la largeur d'un moniteur, dessin des trois pictogrammes (même trait que les icônes existantes), critères et porte humaine à la suite des existants.
