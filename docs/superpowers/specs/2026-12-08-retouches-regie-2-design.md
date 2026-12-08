# Retouches de la Régie, deuxième série

Date : 2026-12-08. Retours de l'utilisateur après essai de v0.1.65 sous Windows, captures à l'appui : « le liseré n'est toujours pas parfait sur les miniatures » ; « dans le menu pause pas d'option de choix de musique, dans la scène fin pas d'option de choix de musique » ; « quand je réduis la section à gauche, la vidéo doit rester centrée et optimisée en termes de taille ».

Retouches chirurgicales : rien d'autre ne change.

## 1. Liseré des vignettes : la vraie cause

La première série a corrigé l'anneau de focus. Ce que l'utilisateur montre est autre chose : la vignette de la scène « Webcam », dont le bloc webcam occupe tout le cadre. Ce bloc a son propre rayon (3 px) et son propre liseré violet intérieur (`.bloc[data-type="webcam"]`, `box-shadow: inset`), posés dans une vignette qui a un autre rayon et son propre bord : deux contours d'arrondis différents se superposent, visibles en permanence.

- Un bloc qui touche un bord de la vignette ne dessine pas de contour le long de ce bord et suit l'arrondi de la vignette (rognage par la vignette). Un bloc plein cadre n'a donc ni liseré propre ni rayon propre : seulement sa teinte et son pictogramme.
- Un bloc qui ne touche pas les bords (webcam en médaillon de « Jeu + Webcam ») garde son liseré, avec un rayon concentrique à celui de la vignette.
- Vaut pour tous les types de blocs, pas seulement la webcam.
- Le contour de la vignette elle-même (repos, focus, scène choisie en rouge) reste le seul contour extérieur, d'un seul rayon.

Tests : sur la vignette d'une scène dont un bloc est plein cadre, aucun `box-shadow` ni `border` calculé sur ce bloc, et son rayon effectif est celui de la vignette ; médaillon : liseré présent ; capture de référence de la bande régénérée et regardée au zoom 400 %.

## 2. Musique : une ligne « Musique » dans les calques de chaque scène

Constat sur les captures : la scène Démarrage a un calque « Musique » (créé par défaut), Pause et Fin n'en ont pas, et rien dans leur liste de calques ne dit qu'on peut en mettre une. L'entrée existe dans le menu Ajouter, mais l'utilisateur ne l'y cherche pas : il attend le choix de la musique là où il la voit sur Démarrage.

- La liste des calques de chaque scène montre toujours une ligne « Musique », à la même place que sur Démarrage. À droite : le nom du fichier, ou « Aucune ».
- La sélectionner ouvre, dans la rangée d'outils, le même choix de fichier qu'aujourd'hui, avec en tête « Aucune » et en fin « Ouvrir le dossier des musiques ». Choisir un fichier crée ou change la musique de la scène ; « Aucune » la retire.
- L'entrée « Musique » du menu Ajouter est supprimée : une fonction, un seul chemin.
- Aucun changement du format de `scenes.json` : une scène sans musique reste une scène sans élément Musique ; la ligne « Aucune » est une affaire d'interface.
- Dossier de musiques vide : la rangée d'outils le dit et propose d'ouvrir le dossier.

Tests (bureau et iPad) : ligne « Musique » présente sur les six scènes livrées et sur une scène sans musique, « Aucune » affiché ; choisir un fichier sur Pause puis sur Fin crée le calque et la tranche Musique du mixeur ; « Aucune » le retire ; le menu Ajouter n'a plus d'entrée Musique ; place de la ligne identique d'une scène à l'autre.

## 3. Le Résultat reste centré et aussi grand que possible

Constat sur la capture : la vidéo du Résultat est calée à gauche de son volet, avec un vide à droite, et ne profite pas de la place quand on réduit le volet Plan.

- La vidéo occupe le plus grand rectangle au format de la sortie qui tient dans la zone libre du volet Résultat (largeur et hauteur disponibles entre l'en-tête du volet et la ligne d'état du flux), centré horizontalement. Le bandeau ON AIR reste collé au-dessus, de la même largeur que la vidéo, et la ligne d'état reste sous la vidéo, alignée sur elle.
- Recalcul pendant le déplacement du séparateur, au redimensionnement de la fenêtre, au changement d'échelle Windows et à l'ouverture ou fermeture d'un bandeau d'information. La fenêtre native de l'aperçu suit sans retard visible ni débordement sur l'interface.
- Les bornes du séparateur ne changent pas dans ce lot.

Tests : pour plusieurs positions du séparateur et tailles de fenêtre, le cadre demandé à l'aperçu natif est centré dans le volet (marges gauche et droite égales à 1 px près), au format de la sortie, et l'une de ses deux dimensions atteint la place disponible ; le bandeau ON AIR a la largeur du cadre ; aucun chevauchement avec la console.

## Vérification humaine

Sous Windows : vignette « Webcam » sans double contour ; ligne « Musique » sur Pause et Fin, musique choisie puis entendue sur le direct ; séparateur déplacé de bout en bout, vidéo toujours centrée et aussi grande que possible, à 100 %, 125 % et 150 % d'échelle.
