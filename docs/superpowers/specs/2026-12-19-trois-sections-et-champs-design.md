# Trois sections de réglages, paires de réglages, champs en creux, « Session Stream »

Date : 19 décembre 2026. Demandes de l'utilisateur sur la v0.1.133, choix tranchés avec lui :

- « Style vient à côté de Taille, Couleur à côté d'Alignement, ça fait gagner 2 lignes. »
- « Les épingles, on les dirait inactives. Tous les calques devraient être mobiles, ou pas, mais il faut le rationaliser. » Choix retenu : trois sections.
- « Les gris des champs, il faut les forcer un peu : trop clairs, bordure trop fine. »
- « Supprimer les textes inutiles » : les deux légendes barrées et le résumé « Toutes les scènes ».
- « Dans l'en-tête des profils, rajouter un nom : "Session Stream" + nom du jeu. » Choix retenu : dans le bouton, à la place du titre.

Cette spec complète `2026-12-19-charte-des-formes-design.md`. Elle remplace la règle « un réglage par ligne » et l'épaisseur des filets.

## Non-objectifs

- Aucun changement du moteur, des commandes Tauri (`commands.rs` garde 60 commandes) ni du format des scènes : Tchat et Alerte restent des superpositions communes, et le Fond reste un élément `Background` de la scène, toujours au plus bas.
- Pas de nouvelle police ni image. La page de tchat de l'iPad n'est pas concernée.

## 1. Trois sections, chacune avec une seule règle

Le panneau des réglages de scène se lit de haut en bas comme l'empilement à l'antenne :

| Section | Contenu | Règle |
| --- | --- | --- |
| « Toutes les scènes » | Tchat, Alerte de sub | communs à toutes les scènes, toujours au-dessus ; pas de poignée |
| « Calques » | Texte, Compte à rebours, Écran, Webcam | propres à la scène, **tous mobiles** (poignée sur chaque rang) |
| « Scène » | Fond, Musique, Transition d'entrée | un seul de chaque par scène, sans position dans la pile : menus déroulants |

- Les épingles disparaissent. Dans « Toutes les scènes », la colonne de la poignée reste vide, pour que les icônes et les noms restent alignés avec ceux des calques.
- Les rangs de Tchat et d'Alerte gardent leur bascule, leur chevron et leur panneau déplié (Alerte : Tester l'alerte, Reconnecter).
- Si la scène n'a aucun calque, la section « Calques » ne montre que le bouton « Ajouter un calque ».
- Les légendes « Du premier plan au fond. Les calques épinglés gardent leur place. » et « Ce qui n'est pas un calque. » sont supprimées. Les titres de section suffisent.
- Le résumé « Toutes les scènes » est supprimé (Tchat et Alerte). L'Alerte garde « ● Reconnexion requise » et « Non installée » quand c'est le cas ; sinon, pas de résumé.

### 1.1 Le Fond dans la section Scène

- Ligne « Fond » de la section Scène, même grille que Musique et Transition : `#theme-bouton` en menu déroulant pleine colonne, qui affiche le thème, puis « · enchaînement » pour Faisceau. Il ouvre le menu du thème actuel (thèmes, Enchaînement, import), auquel s'ajoute en tête l'option « Aucun ».
- « Aucun » retire le Fond de la scène. Choisir un thème quand la scène n'a pas de Fond l'ajoute (ce que faisait l'option Fond du menu Ajouter), puis applique le thème.
- Fond masqué (scènes anciennes, `visible: false`) : le menu affiche « Aucun » ; choisir un thème le rend visible ; « Aucun » le retire. Même règle que la Musique.
- L'option `#ajouter-fond` quitte le menu « Ajouter un calque », qui garde Écran, Webcam, Texte et Compte à rebours.
- Le Fond n'a plus de rang dans la liste, donc plus de panneau déplié ni de bascule propre.

## 2. Paires de réglages

Nouvelle règle, qui remplace « un réglage par ligne » : **deux réglages peuvent partager une ligne quand le second se lit sans libellé** (groupe d'icônes, pastille de couleur). La ligne porte le libellé du premier ; le second garde un nom accessible (`aria-label`) et une infobulle (`title`).

Panneau Texte, dans cet ordre :

| Libellé | Commandes |
| --- | --- |
| Texte | champ pleine largeur |
| Police | menu déroulant pleine largeur |
| Taille | champ de 96 px, puis le groupe G I S |
| Alignement | groupe d'alignement, puis le champ couleur |

Puis « Supprimer le calque ». Les libellés « Style » et « Couleur » disparaissent. Le champ couleur prend la largeur de son contenu (pastille et code). Écart de 8 px entre les deux commandes d'une ligne. Si la seconde ne tient pas, elle passe à la ligne dans la colonne des commandes, sans libellé.

Le compte à rebours, qui a les mêmes réglages de texte, suit la même disposition.

## 3. Champs en creux, filets plus marqués

- **Commandes de saisie en creux** : champ, zone de texte, groupe de boutons, champ couleur ont le fond `--surface-2`. Aujourd'hui, `.champ` et `.champ-couleur` sont sur `--surface`, `.groupe` sur `--surface-2`.
- **Commandes d'action en relief** : boutons secondaires et menus déroulants restent sur `--surface`.
- **Filet unique pour toutes les commandes** : `inset 0 0 0 1.5px var(--line-2)`, au lieu de 1 px en `--line`, pour les champs, zones de texte, groupes, champ couleur, menus déroulants et boutons secondaires. Menu ouvert : même épaisseur en `--accent`. Focus clavier inchangé.
- Le reste de la charte (rayons, hauteurs, zone de toucher) ne change pas.

## 4. Bouton de profil

`#twitch-etat` affiche « Session Stream · <nom du jeu> », où le nom du jeu est la catégorie du profil actif. Sans catégorie, il affiche « Session Stream ». Le point d'état et le chevron ne changent pas ; un nom long est coupé par une ellipse. Le titre du stream n'apparaît plus dans ce bouton ; il reste visible et modifiable dans le menu des profils.

## 5. Tests

Autorisation de l'utilisateur : adapter les tests existants qui visent les légendes, le résumé « Toutes les scènes », les épingles, le Fond (rang, panneau, `deplierFond`), l'option Fond du menu Ajouter, la règle « un réglage par ligne », les couleurs et filets des champs, et le libellé du bouton de profil. Aucun autre test existant ne change.

Nouveaux tests, écrits avant le code :

1. Trois titres de section, dans l'ordre : « Toutes les scènes », « Calques », « Scène ». Tchat et Alerte sont dans la première, sans poignée. Chaque rang de « Calques » a une poignée. Le Fond n'est plus un rang.
2. Aucun pictogramme d'épingle ; aucune des deux légendes ; aucun « Toutes les scènes » hors titre de section.
3. Les icônes et les noms des rangs de « Toutes les scènes » ont la même abscisse que ceux des calques.
4. Fond : le menu de la section Scène affiche le thème ; « Aucun » retire le Fond ; choisir un thème sur une scène sans Fond l'ajoute ; un Fond masqué s'affiche « Aucun » et devient visible au choix d'un thème.
5. Le menu « Ajouter un calque » propose quatre options, sans Fond.
6. Panneau Texte à la largeur par défaut : Taille et G I S sur la même ligne, Alignement et couleur sur la même ligne ; pas de libellé « Style » ni « Couleur » ; G I S et couleur ont un nom accessible.
7. Champ, groupe et champ couleur ont le fond `--surface-2` ; champs, groupes, menus déroulants et boutons secondaires ont un filet intérieur de 1,5 px en `--line-2`.
8. Bouton de profil : « Session Stream · » suivi de la catégorie du profil actif ; sans catégorie, « Session Stream ».

## 6. Laissé au constructeur

Les noms de classes, la structure DOM des sections, la façon d'ajouter « Aucun » au menu du thème.
