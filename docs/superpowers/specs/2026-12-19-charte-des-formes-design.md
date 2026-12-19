# Charte des formes de StreamLight

Date : 19 décembre 2026. Charte validée par l'utilisateur sur le canevas https://claude.ai/artifact/58Xgyst5wEefZjhCK6Nch4 (planches « Audit des formes, v0.1.132 », « Charte des formes », « Réglages de scène, à la charte », « Paramètres, à la charte »).

## Intention

L'audit de la v0.1.132 relève dix rayons différents (0, 4, 8, 12, 14, 14,5, 16, 18, 999, 50 %) sans règle qui les relie. Il relève aussi des champs dont l'extrémité visible est une ellipse de 22 × 14, des carrés au milieu des pilules, deux placements de libellé dans un même panneau, des hauteurs de 22, 28, 29, 36 et 44 px côte à côte, et des débordements dans Paramètres. L'utilisateur demande la rigueur d'une application professionnelle : chaque forme découle d'une règle.

## Non-objectifs

- Aucun changement de comportement, du moteur, des commandes Tauri (`commands.rs` garde 60 commandes) ni du format des scènes.
- Pas de nouvelle police ni image.
- La page de tchat de l'iPad (`ui/src/chat`) n'est pas concernée par ce lot.
- Les couleurs et la typographie ne changent pas, sauf mention.

## 1. Rayons

Six rayons, chacun pour un rôle. Jetons CSS dans `:root` de `ui/src/main/main.css`, qui remplacent `--r-1` à `--r-4` (supprimer les anciens jetons une fois plus aucun usage) :

| Jeton | Valeur | Rôle |
| --- | --- | --- |
| (pilule) | moitié de la hauteur, `--r-pilule` | toute commande d'une ligne : bouton, menu déroulant, champ, groupe de boutons, bascule, état, curseur, vumètre |
| (cercle) | `50%` | point d'état, pastille de couleur |
| `--r-surface` | 16px | menus, panneaux flottants (`.popover`), volets (`.lateral`) |
| `--r-rang` | 10px | rangs de liste, options de menu, cartes de scène |
| `--r-objet` | 6px | touche de raccourci (`.fiche-touche`, `.scene-numero`), affiche de thème, code QR |
| (vif) | 0 | images de travail : Plan, Résultat, bandeau ON AIR |

- **Champ de plusieurs lignes** (zone de texte) : 14 px, le rayon d'un champ d'une ligne.
- **Concentricité.** Quand un élément est posé à moins de 8 px du bord de son contenant, son rayon vaut le rayon du contenant moins l'écart. Exemples : menu 16, écart 6, option 10 ; groupe de 28 (rayon 14), écart 2, segments de 24 (rayon 12) ; champ couleur 28, pastille de 18 à 5 px (cercle) ; jaquette de catégorie de profil posée à 6 px d'un rang de 10 : rayon 4. Une image collée au bord d'une surface prend le rayon de la surface sur ses coins communs (vignette d'une carte de scène).
- Aucune autre valeur de rayon fixe dans la feuille de style.

**Règle de classement.** Un bouton qui est un élément de liste (option de menu, ligne de profil, « Nouveau profil » dans la liste) est un rang (10). Un bouton isolé est une pilule.

## 2. Hauteurs

| Hauteur | Pour |
| --- | --- |
| 20 | piste de bascule |
| 28 (`--h-compact`) | toute commande dans un panneau, un volet, une liste ou un menu |
| 36 (`--h`) | commandes de la barre du haut ; rangs de liste |
| 44 | zone de toucher, toujours invisible |

En tactile, les jetons existants passent 28 à 36 et 36 à 44 ; rien d'autre ne change.

À corriger : crayon et « … » de la fiche de scène (36 vers 28), « Détacher » et « Réinitialiser » (36 vers 28), boutons On du mixeur (29 vers 28), touches G I S et alignement (36 vers 28, voir 4).

## 3. Contours et zone de toucher

- Jamais de `border` visible ni transparente pour dessiner ou agrandir une commande. Commande secondaire et champ : `box-shadow: inset 0 0 0 1px var(--line)`. Menu ouvert : filet `--accent`. Focus clavier : anneau de 2 px décalé de 2 px, qui suit le rayon.
- **La zone de toucher de 44 px est un pseudo-élément invisible.** Pour un champ, qui ne peut pas porter de pseudo-élément, l'envelopper dans un `<label>` dont le `::before` agrandit la zone : un appui sur la zone focalise le champ sans JavaScript. Supprimer la bordure transparente de 8 px et le `background-clip` de `.calque-panneau .champ`, cause des extrémités en ellipse.
- Surfaces flottantes : filet de 1 px et ombre portée, inchangés.
- Poignées des séparateurs : 32 × 4 (horizontal) et 4 × 32 (vertical), pilule, `--line-2`.

## 4. Groupes de boutons

Style (G I S) et Alignement deviennent des groupes : une pilule de 28 px, fond `--surface-2`, filet `--line`, écart intérieur de 2 px ; segments de 24 × 32 px, rayon 12, segment actif en `--accent` / `--on-accent`. Mêmes identifiants, rôles et `aria-pressed` / `role="radio"` qu'aujourd'hui.

## 5. Libellés et alignements dans les panneaux

- **Un réglage par ligne, libellé toujours à gauche,** dans une colonne fixe : 88 px dans les panneaux de calques, 120 px dans Paramètres. Lignes au pas de 36 px (commande de 28 + 8). Plus aucun libellé au-dessus d'une commande, plus aucune paire de réglages sur une même ligne, quelle que soit la largeur.
- Dans un panneau de calque, la colonne des libellés commence à l'abscisse du nom du calque ; les commandes finissent à 8 px du bord droit du rang.
- Une action sans libellé (Tester l'alerte, Reconnecter) se place dans la colonne des commandes.
- Un bouton sans fond (discret) aligne son texte sur la colonne : marge négative égale à son retrait. C'est le cas de « Supprimer le calque », aligné sur les libellés.
- Section Scène : les menus finissent à la même abscisse que les commandes des panneaux de calques.

## 6. Rangs de calques

- Rayon 10, rang choisi inchangé (fond accent 14 %, filet accent 50 %).
- La légende « Du premier plan au fond. Les calques épinglés gardent leur place. » passe sur sa propre ligne, sous le titre « Calques », et peut aller à la ligne.
- **Le nom passe avant le résumé.** Grille `20px 20px minmax(0, max-content) minmax(0, 1fr) 44px 28px`. Un résumé qui ne tient pas en entier n'est pas affiché (mesure au dessin et au redimensionnement, comme `ajusterReconnecter`) ; il reste lisible dans le panneau déplié. Le nom n'est coupé que s'il ne tient pas seul.

## 7. Paramètres

- Panneau de 26rem, rayon 16, retrait 16.
- Grille `120px minmax(0, 1fr)`, écart de 12 px ; les menus occupent toute la colonne des commandes.
- iPad, en colonne dans la colonne des commandes : le QR (112 px, rayon 6), l'adresse sur une ligne coupée par une ellipse (titre au survol = adresse complète), puis « Copier l'adresse ». Le libellé « iPad » s'aligne sur le haut du QR.
- Aucun bouton ne déborde de la colonne.

## 8. Reste de l'interface

Appliquer les mêmes règles partout dans la fenêtre principale et la fenêtre Résultat détachée :

| Élément | Avant | Après |
| --- | --- | --- |
| `.popover` (tous les menus et panneaux flottants) | 12 | 16, retrait 6 pour les menus |
| options de menu (thème, musique, transition, durée, police, ajout, caméra…) | pilules | rangs de 10 |
| `.pf-profil`, `.pf-radio`, `.pf-cat-opt`, `.pf-menu > .btn` | 8 | 10 |
| `.pf-titre` (zone de texte du titre) | 12 | 14 |
| `.pf-cat` (catégorie avec jaquette) | 12 | 10, jaquette 4 (concentrique) |
| `.scene-btn` (cartes de scène) | 8 | 10, vignette au rayon de la carte sur ses coins communs |
| `.fiche-touche`, `.scene-numero`, affiche de thème | 4 | 6 |
| `.ipad-qr` | 8 | 6 |
| `.vu-barre` | 4 | pilule |
| `.separateur > span`, `.separateur-h > span` | 6 × 48 | 4 × 32 |

## 9. Tests

Autorisation de l'utilisateur : adapter les tests existants qui mesurent une forme, une hauteur ou une mise en page que la charte change (rayons, hauteurs du crayon, du « … », des boutons On, paires Police / Taille et Style / Alignement du lot précédent, mise en page de Paramètres). Aucun autre test existant ne change.

Nouveaux tests, écrits avant le code, sur la fenêtre principale à 1440 × 900 et en iPad :

1. **Inventaire des rayons.** Dans les états défaut, calque Texte déplié, Paramètres ouvert, menu Ajouter ouvert, menu du thème ouvert et menu des profils ouvert, chaque élément visible qui a un fond, un filet ou une ombre a un rayon parmi : 0, 6, 10, 16, la moitié de sa hauteur (à 0,5 px près), 50 %, 14 pour une zone de texte, ou une valeur concentrique déclarée (12 pour les segments, 4 pour la jaquette).
2. **Une seule courbure par champ.** Les champs des panneaux ont une boîte visible de 28 px de haut (36 en tactile), un rayon égal à la moitié de cette hauteur et aucune bordure.
3. **Zone de toucher.** Un appui à 6 px au-dessus d'un champ du panneau Texte le focalise.
4. **Hauteurs.** Dans les panneaux, volets et menus, aucune commande n'a une autre hauteur que 28 px (36 en tactile) ; dans la barre du haut, 36 px (44 en tactile).
5. **Groupes.** Style et Alignement : conteneur de 28 px en pilule, segments de 24 px à 2 px du bord.
6. **Libellés.** Dans le panneau Texte, chaque libellé est à gauche de sa commande, tous à la même abscisse, toutes les commandes à la même abscisse ; Police et Taille sont sur deux lignes différentes. Le texte de « Supprimer le calque » commence à l'abscisse des libellés (à 1 px près).
7. **Résumés.** Un calque texte au nom long n'affiche pas de résumé ; « Alerte de sub » affiche « Toutes les scènes » en entier ; aucun résumé n'est coupé par une ellipse.
8. **Paramètres.** Colonne de libellés de 120 px ; adresse iPad sur une ligne ; aucun bouton ne dépasse le bord droit de la colonne des commandes.
9. **Poignées des séparateurs** : 32 × 4 et 4 × 32.

## 10. Laissé au constructeur

Les noms de classes, la façon de mesurer les résumés, l'ordre des modifications dans la feuille de style.
