# Retouches de la Régie : boutons du mixeur, vignettes de scène, musique sur Pause et Fin

Date : 2026-12-07. Demande de l'utilisateur, après essai sous Windows : « le texte dans les boutons en bas des vumètres déborde et la typo est random » ; « dans les miniatures des scènes, lorsqu'elles sont éclairées violet, les arrondis sont mal gérés par la surbrillance » ; « quand une miniature de scène est sélectionnée, pas la peine de rajouter un point rouge : le numéro, la miniature et son nom deviennent rouges » ; « pouvoir mettre une musique dans les scènes Pause et Fin ».

Lot de retouches chirurgicales : rien d'autre ne change.

## 1. Boutons sous les vumètres (Actif / Coupé)

Constat (capture `ui/screenshots/main/main-desktop-edition.png`) : le libellé touche le bord droit de la pilule, et sa typographie ne correspond à aucun autre bouton.

- Géométrie du bouton icône + texte du cahier des charges design : marge côté icône égale à (hauteur - icône) / 2, marge côté texte compensée pour la pilule, écart icône / texte de 8 px.
- La largeur ne change pas entre « Actif » et « Coupé » : elle est réservée pour le plus long des deux libellés.
- Même typographie que les autres boutons secondaires de la Régie (famille, corps, graisse, largeur de la variable Archivo) : une seule définition, pas de valeur propre à ces boutons.
- Les trois tranches (Micro, Jeu, Musique) tiennent toujours dans la console de 320 px.

Tests (bureau et iPad) : pour chaque bouton de tranche, dans les deux états, `scrollWidth <= clientWidth` et le libellé est à au moins la marge prévue du bord ; largeur identique dans les deux états ; police calculée identique à celle d'un bouton secondaire de référence ; cible tactile de 44 px.

## 2. Surbrillance violette des vignettes de scène

Constat : sur la vignette éclairée en violet, le fond teinté et le liseré n'ont pas le même arrondi, les angles bavent.

- Un seul rayon pour la vignette ; liseré et voile suivent ce rayon (liseré par `box-shadow` ou `outline` sur l'élément arrondi, contenu rogné par `overflow: hidden` sur le même élément). Rayons concentriques si un élément est imbriqué.
- Aucune différence de taille de la vignette entre les états (pas de bordure qui décale).

Tests : rayon calculé identique pour la vignette, son voile et son liseré dans l'état violet ; boîte de la vignette identique dans tous les états ; capture de référence mise à jour.

## 3. Scène sélectionnée : rouge, sans point

- La scène sélectionnée (celle que montre le Résultat) se signale par trois éléments en rouge antenne (`#ff4433`) : le liseré de la vignette, la pastille du numéro et le nom.
- Le point rouge ajouté aujourd'hui sur la scène sélectionnée est supprimé.
- Le contraste du nom rouge sur le châssis reste d'au moins 4,5:1 ; sinon garder le nom en clair et gras, et le signaler dans le rapport plutôt que de livrer un texte illisible.
- L'état violet (survol, focus) reste distinct du rouge et ne le remplace pas sur la scène sélectionnée.
- L'information ne repose pas sur la couleur seule : le nom reste en gras et `aria-current` (ou l'attribut déjà utilisé) est conservé.

Tests : sur la scène sélectionnée, couleur calculée du liseré, du numéro et du nom ; aucun élément « point » dans la vignette ; une seule scène dans cet état ; les autres inchangées.

## 4. Musique sur Pause et Fin

L'utilisateur demande de pouvoir mettre une musique dans Pause et Fin. Le code le permet déjà en principe (Ajouter > Musique sur toute scène, une musique par scène) : c'est donc soit un défaut, soit un parcours qui échoue sous Windows. À traiter comme un diagnostic, cause d'abord :

- Écrire un test d'interface qui ajoute une musique à chacune des six scènes livrées, une par une, puis sur plusieurs à la fois, et vérifie le calque Musique, l'état de l'entrée « Musique » du menu Ajouter en changeant de scène (elle ne doit être désactivée que sur une scène qui en a déjà une) et la tranche Musique du mixeur.
- Écrire un test du cœur et du moteur simulé : scènes Pause et Fin avec Musique, passage à l'antenne, départ et arrêt de la lecture, volmètre branché sur la scène à l'antenne.
- Si un défaut apparaît, le corriger à sa cause. Si tout passe, ne rien inventer : le dire dans le rapport, avec ce qui reste à observer sous Windows (journal de l'appli lors de l'ajout sur Pause).

## Contraintes

Modifications chirurgicales, style existant respecté, `unsafe` inchangé, textes en français. Captures d'écran de référence régénérées.

## Vérification humaine

Sous Windows : libellés des boutons du mixeur entiers dans les deux états ; angles nets sur la vignette violette ; scène sélectionnée en rouge sans point ; musique ajoutée à Pause et à Fin, entendue sur le direct.
