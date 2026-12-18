# Textes : même rendu dans Plan et Résultat, taille, police, styles et couleur

Date : 2026-12-18. Demandé par l'utilisateur, avec une photo de la v0.1.126 à l'antenne. Choix confirmés par l'utilisateur : la hauteur du cadre suit le texte, les comptes à rebours reçoivent les mêmes réglages, et les tests de l'ancien rendu des textes peuvent être adaptés.

## Problème constaté

Le même calque de texte s'affiche très différemment selon la vue :

- dans Plan (vue de composition), l'interface dessine elle-même le texte : grand, sur trois lignes, dans une autre police ;
- dans Résultat (sortie vidéo), la source `text_gdiplus` reçoit une police de la hauteur du cadre (`crates/engine/src/text.rs`), écrit tout sur une seule ligne, puis l'élément est réduit pour tenir dans le cadre : le texte est petit, sur une ligne.

L'utilisateur exige que les deux vues concordent.

## Principe retenu : un seul moteur de rendu pour les deux vues

Les calques Texte et Compte à rebours sont dessinés par le moteur de texte de StreamLight : cosmic-text et tiny-skia, déjà utilisés par `crates/chat-render`. Le rendu est une image RGBA à la taille exacte du cadre, en pixels du canevas.

- **Résultat :** cette image est posée dans la vidéo par une `image_source`, sans mise à l'échelle, comme le panneau du tchat (deux fichiers PNG alternés, voir `crates/app/src/chat_overlay.rs`). `text_gdiplus` n'est plus utilisée pour ces calques.
- **Plan :** l'interface affiche la même image dans le cadre, réduite à l'échelle de la vue. Ce que l'on voit en Plan est donc exactement ce qui part à l'antenne : même police, même taille relative, mêmes retours à la ligne, même position.
- **Après une modification** (contenu, réglage, largeur du cadre), l'image est redessinée et les deux vues sont à jour en moins de 100 ms. Pendant un redimensionnement à la souris, au doigt ou au stylet, le rendu suit en continu, une vingtaine de fois par seconde au moins, sans saut à la fin.
- **Compte à rebours :** il est redessiné chaque seconde, et au rythme nécessaire pendant ses animations éventuelles.

## Réglages d'un calque de texte

Ils s'appliquent aux calques Texte et Compte à rebours, et se trouvent dans le menu « Texte » du calque, à l'endroit où l'on édite aujourd'hui le texte.

| Réglage | Commande | Valeur par défaut |
| --- | --- | --- |
| Taille | Champ numérique, en pixels d'un canevas de 1080 px de haut (suit la hauteur réelle du canevas), de 8 à 400 | voir Migration |
| Police | Liste des polices installées et des polices embarquées (Archivo), filtrable par saisie, chaque nom affiché dans sa police | Segoe UI ; repli Archivo si absente |
| Gras | Bouton à bascule | activé (proche de l'actuel Segoe UI Semibold) |
| Italique | Bouton à bascule | désactivé |
| Souligné | Bouton à bascule | désactivé |
| Couleur | Sélecteur de couleur, avec la valeur hexadécimale modifiable | couleur de texte du thème du fond, sinon `#f2efe9` |
| Alignement | Gauche, centre, droite | centre |

Les règles de design de l'utilisateur s'appliquent :

- une fonction ne se déclenche que d'une seule façon ;
- les commandes gardent leur place dans tous les modes ;
- un menu qui se déplie porte une encoche (chevron) ;
- tout fonctionne à la souris, au tactile et au stylet ;
- le design reste sobre.

Le souligné est dessiné par le moteur, sous chaque ligne, à la position et à l'épaisseur de soulignement fournies par la police.

## Cadre et retours à la ligne

- **Largeur :** c'est la largeur du cadre qui fixe la longueur des lignes. Changer la largeur fait passer le texte sur plus ou moins de lignes, sans jamais changer la taille des caractères.
- **Hauteur :** elle suit le texte, c'est-à-dire le nombre de lignes multiplié par la hauteur de ligne. Rien n'est jamais coupé. Les poignées de redimensionnement ne règlent que la largeur et la position ; changer la taille, la police ou le contenu met la hauteur à jour.
- **Mot trop long :** un mot plus long que la largeur du cadre est coupé à la lettre.
- **Retours à la ligne saisis :** ceux que l'utilisateur tape dans le texte sont respectés.
- **Ancrage :** le haut du cadre est fixe, la hauteur s'ajoute vers le bas.

## Migration des scènes existantes

Les calques enregistrés sans réglage reçoivent, au premier chargement :

- une taille qui reproduit l'affichage actuel à l'antenne : la plus grande taille inférieure ou égale à la hauteur du cadre pour laquelle le texte tient sur une ligne dans la largeur du cadre ;
- les autres réglages par défaut.

Le Résultat ne change donc presque pas, et le Plan le rejoint. Le fichier des scènes reste lisible par l'ancienne version : les nouveaux champs sont facultatifs.

## Contraintes

- Le modèle des calques reste dans `crates/core`, avec le style du texte et ses valeurs par défaut. La mise en page (lignes, hauteur, mesure de la taille de migration) est pure, en Rust, et testée sans libobs. Polices de test : Archivo, embarquée.
- `unsafe` reste interdit hors des deux fichiers déjà autorisés (`preview_gpu.rs`, `shader_source.rs`).
- Aucune nouvelle police ni image tierce dans le dépôt. Les polices proposées sont celles du système et Archivo.
- Coût : un rendu ne se refait que si quelque chose a changé (et chaque seconde pour un compte à rebours). Aucun rendu par image vidéo.
- Tests :
  - l'utilisateur autorise l'adaptation ou le remplacement des tests de l'ancien rendu des textes (`crates/engine/tests/text.rs`, et tout test qui vérifie l'ancien rendu des textes ou leur dessin dans l'interface) ;
  - tout autre test existant reste intouché ; si un autre test casse, corriger le code.

## Vérification

- **Tests Rust :**
  - retours à la ligne selon la largeur, taille inchangée quand la largeur change ;
  - hauteur égale au nombre de lignes multiplié par la hauteur de ligne ;
  - mot trop long coupé à la lettre, retours à la ligne saisis respectés ;
  - alignements, gras, italique, souligné, couleur ;
  - migration : taille qui tient sur une ligne ;
  - lecture d'un ancien fichier de scènes ;
  - rendu identique (octet par octet) pour les mêmes entrées.
- **Playwright :**
  - le menu Texte offre les réglages ;
  - chaque réglage est enregistré et relu ;
  - changer la largeur du cadre change le nombre de lignes sans changer la taille ;
  - l'image affichée en Plan est celle du moteur.
- **Contrôle de concordance :** pour quelques textes, le rendu destiné à l'antenne et l'image affichée en Plan, ramenés à la même taille, ne diffèrent pas au-delà de l'arrondi du redimensionnement.
- CI complète verte, release publiée.
- **À tester sous Windows par l'utilisateur :**
  - concordance Plan et Résultat sur ses scènes ;
  - polices installées ;
  - redimensionnement du cadre ;
  - compte à rebours ;
  - absence de flou.
