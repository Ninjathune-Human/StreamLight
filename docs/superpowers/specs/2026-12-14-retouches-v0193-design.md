# Retouches après le test de la v0.1.93

Date : 2026-12-14. Demandes de l'utilisateur après essai sous Windows, plein écran 21:9 (ses mots entre guillemets).

## Demandes et lecture retenue

1. « En plein écran 21/9 le menu a un ascenseur, ce qui n'est pas normal. »
   Précision de l'utilisateur : « dans Calques, quand je bouge la molette, les textes défilent de quelques pixels alors que j'ai plein d'espace en dessous ». Le conteneur est donc la liste des calques : son contenu la dépasse de quelques pixels alors qu'il tient visuellement. Trouver l'enfant qui déborde (zone de toucher en pseudo-élément, marge, fondu de bord, élément transformé) et l'empêcher de compter dans la hauteur de défilement. Critère : quand les calques tiennent, `scrollHeight` = `clientHeight` et la molette ne change pas `scrollTop`, à 1440 x 900, 2560 x 1080 et 3440 x 1440, à la souris et au toucher, calque déplié ou non tant qu'il tient.
   Aucun conteneur de la fenêtre principale n'affiche d'ascenseur quand son contenu tient. Le conteneur fautif n'est pas identifié : chercher tous les éléments qui défilent (fiche de scène, liste des calques, volets, page) aux tailles 2560 x 1080 et 3440 x 1440, à l'échelle 100 %, fenêtre maximisée, avec la scène de démonstration et le calque Webcam déplié. Cause connue d'un cas voisin : une zone de toucher (`::before` de 44 px) du dernier rang qui dépasse de quelques pixels. Corriger la cause, pas masquer l'ascenseur. Quand le contenu ne tient vraiment pas, le défilement reste possible sans ascenseur visible, avec le fondu de bord existant.

2. « Quand on clique sur Tchat il s'illumine en violet, mais Alerte de sub non : il faut qu'ils aient tous le même comportement. »
   Toutes les lignes de calque (Webcam, Écran, Texte, Tchat, Alerte de sub, Musique, Transition, Fond et les autres) se sélectionnent et se surlignent de la même façon au clic, au toucher et au clavier. Un seul calque sélectionné à la fois. Le second clic sur la ligne sélectionnée la relâche, comme aujourd'hui pour Tchat s'il le fait ; sinon même règle que Tchat.

3. « Enlever les flèches Monter/Descendre, la poignée à généraliser sur tous les titres suffit. »
   Les boutons Monter et Descendre disparaissent, avec leur code et leurs tests. Chaque ligne de calque porte la poignée de glisser, sauf Fond, qui reste toujours tout en bas (c'est le fond). Au clavier, la poignée prend le focus et les flèches haut et bas déplacent le calque : c'est le même geste, rendu accessible.

4. « Quand on clique sur Webcam on doit avoir directement accès aux réglages. »
   Le calque Webcam déplié montre directement ses réglages d'image (luminosité, contraste, balance des blancs, miroir, Réinitialiser), sans la rubrique repliable « Image » intermédiaire ni son encoche.

5. « Diminuer les potentiomètres, ils sont bien trop grands. »
   Confirmé par l'utilisateur : les trois curseurs de réglage de la Webcam (luminosité, contraste, balance des blancs), « réduction de 40 % environ ». Le capuchon (largeur et hauteur) et l'épaisseur de la piste passent à environ 0,6 fois leur taille de la v0.1.93 ; le capuchon reste tourné (étroit dans le sens de la course) ; la zone de prise reste d'au moins 44 px au doigt par pseudo-élément. Les curseurs du mixeur ne changent pas.

6. « Réduire de 15 % en largeur et de 20 % en hauteur la taille des boutons On/Off, sans changer la taille des textes. »
   Mesurer la largeur et la hauteur actuelles de la touche On/Off à la souris et au toucher, appliquer exactement 0,85 et 0,80, arrondis au demi-pixel. Taille du texte inchangée. Largeur toujours égale en On et en Off, halo vert ou rouge conservé, zone de clic d'au moins 44 x 44 par pseudo-élément.

7. « Mettre un halo violet hors stream et rouge quand on est en stream. »
   La scène active de la bande des scènes : contour, halo, numéro, nom et pictogrammes en violet (`--accent`) hors direct, en rouge (`--danger`) pendant le direct. Même géométrie, même épaisseur, même halo qu'aujourd'hui ; seule la teinte suit l'état du direct. L'enseigne ON AIR ne change pas.

## Hors périmètre

Le mixeur (hors touche On/Off), la page de tchat, les profils, l'alerte de sub elle-même, toute fonction nouvelle.

## Tests

- Les tests existants qui vérifient l'ancien dessin (flèches Monter et Descendre, rubrique Image repliable, scène active toujours rouge, dimensions de la touche On/Off, dimensions des curseurs d'Image) sont mis à jour pour vérifier le nouveau dessin demandé par l'utilisateur, et seulement sur ces points. Chaque modification est listée dans DECISIONS.md avec la demande de l'utilisateur qui la justifie.
- Nouveaux tests : aucun ascenseur visible et aucun débordement à 2560 x 1080 et 3440 x 1440 ; sélection identique pour chaque type de calque ; poignée sur chaque ligne sauf Fond, et déplacement au clavier ; réglages de la Webcam visibles dès le dépliage ; dimensions de la touche On/Off à 0,85 et 0,80 de l'ancienne, texte inchangé ; teinte du contour et du halo de la scène active hors direct et en direct.
