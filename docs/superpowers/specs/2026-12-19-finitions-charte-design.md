# Finitions de la charte : avertissements, titre « Calques », curseurs, mise à jour, connexion, code couleur

Date : 19 décembre 2026. Défauts relevés sur la v0.1.134 et points restés hors charte. L'utilisateur a demandé : « corrige tout ». Il a choisi le libellé à gauche pour les curseurs.

Complète `2026-12-19-charte-des-formes-design.md` et `2026-12-19-trois-sections-et-champs-design.md`.

## Non-objectifs

- Aucun changement du moteur, des commandes Tauri (`commands.rs` garde 60 commandes) ni du format des scènes.
- Pas de nouvelle police ni image. La page de tchat de l'iPad n'est pas concernée.

## 1. Un avertissement ne disparaît jamais

Constat : à 1440 × 900, « ● Reconnexion requise » de l'Alerte est masqué par la règle « un résumé qui ne tient pas en entier n'est pas affiché » (134 px nécessaires, 121 disponibles).

Nouvelle règle : un résumé qui est un **état** (point coloré suivi d'un texte : « Reconnexion requise », « Non installée ») n'est jamais masqué. S'il ne tient pas en entier, il se réduit à son point. Le texte passe alors en infobulle (`title`) et reste dans le nom accessible du rang. Le nom du calque garde la priorité sur le reste. Les résumés descriptifs (police et taille, durée) gardent la règle actuelle.

## 2. Un vrai titre « Calques »

Constat : le titre « Calques » est placé en absolu dans le `li` de l'Alerte (choix fait pour ménager les tests), et il est décalé de 4 px : 24 px contre 20 pour « Toutes les scènes » et « Scène ».

- Les trois titres de section sont des éléments de même niveau et de même style, hors des rangs, à la même abscisse.
- Chaque titre est suivi de sa liste : Tchat et Alerte dans la première, les calques de la scène dans la seconde (l'identifiant `#calques` reste à cette liste si possible), puis la section Scène.
- Plus aucun titre ni aucune marge réservée à l'intérieur d'un rang.
- Les écarts verticaux entre un titre et sa liste, et entre deux sections, sont les mêmes pour les trois sections.

## 3. Curseurs : libellé à gauche

Comme dans Lightroom : libellé, curseur, valeur sur une même ligne, au pas de 36 px.

- **Volet Vidéo** (Luminosité, Contraste, Balance des blancs, Teinte) : colonne de libellés à la largeur du plus long (« Balance des blancs »), commune aux quatre lignes. Le curseur occupe le reste ; la valeur est alignée à droite, en chiffres tabulaires, sur une largeur fixe. « Réinitialiser » reste en dessous, à sa place.
- **Panneau du Tchat** (taille du texte) : même disposition dans la colonne de 88 px des panneaux de calques. Le libellé devient « Taille », la valeur garde « % ».
- Piste et poignée inchangées ; mêmes identifiants (`image-brightness`, `tchat-taille`…), mêmes noms accessibles.

## 4. Ligne « Mise à jour disponible » et panneau de connexion Twitch

Ils n'avaient pas été revus. Leur appliquer la charte comme au reste :
- rayons du tableau ;
- hauteur 28 dans les panneaux flottants ;
- filet de 1,5 px en `--line-2` ;
- saisies en creux ;
- libellés à gauche s'il y a des réglages ;
- zone de toucher invisible.

Le code de connexion affiché est un objet (rayon 6), s'il a un fond.

## 5. Code couleur en majuscules

Le champ couleur affiche le code en majuscules (`#F2EFE9`), à l'affichage comme après saisie. La saisie accepte minuscules et majuscules, comme aujourd'hui. Rien ne change dans la valeur enregistrée si le format actuel l'impose ; sinon, enregistrer en majuscules.

## 6. Tests

Autorisation de l'utilisateur : adapter les tests existants qui visent :
- la structure de la liste des calques (vrai titre « Calques ») ;
- l'avertissement de l'Alerte ;
- les curseurs ;
- la ligne de mise à jour ;
- le panneau de connexion Twitch ;
- le code couleur.

Aucun autre test existant ne change.

Nouveaux tests, écrits avant le code :

1. À 1440 × 900, Alerte en reconnexion requise : le point d'état est visible ; le texte est visible en entier ou porté par l'infobulle et le nom accessible ; il n'est jamais masqué en entier. Dans un panneau large, le texte est visible en entier.
2. Les trois titres de section ont la même abscisse, la même taille et la même graisse. Aucun titre n'est descendant d'un rang.
3. Volet Vidéo : pour les quatre curseurs, libellés à la même abscisse, curseurs à la même abscisse et de même largeur, valeurs alignées à droite ; libellé, curseur et valeur ont le même centre vertical (à 1 px près).
4. Panneau du Tchat : libellé « Taille » dans la colonne des libellés, curseur et valeur sur la même ligne.
5. Le test d'inventaire des rayons et le test des hauteurs (`charte.spec.ts`) couvrent aussi le panneau de connexion ouvert et la ligne de mise à jour visible. Ajouter une option au mock si besoin.
6. Le champ couleur affiche `#F2EFE9` pour la couleur par défaut ; une saisie en minuscules s'affiche en majuscules.

## 7. Laissé au constructeur

La structure DOM exacte des sections et la façon de mesurer l'avertissement.
