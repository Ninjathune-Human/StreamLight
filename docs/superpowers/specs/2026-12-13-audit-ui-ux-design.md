# Corrections de l'audit UI-UX

Date : 2026-12-13. Demande de l'utilisateur : « corrige les suggestions suite audit ».
Source : l'audit de cohérence du 2026-12-12 (fenêtre principale `ui/src/main`, page de tchat `ui/src/chat`).

## Intention

L'interface a été dessinée écran par écran. Chaque écran est juste, mais les valeurs ont divergé d'un lot à l'autre : 17 rayons, 13 tailles de texte, une quarantaine de couleurs écrites en dur, deux dessins d'interrupteur, trois constructions de menu. L'objectif est de donner à StreamLight un système unique, puis d'unifier les composants, puis de soigner la sensation et la stabilité.

## Objectifs, hors périmètre, échecs à éviter

- Objectif : une seule échelle par grandeur, un seul dessin par fonction, un retour à chaque appui, aucune commande qui bouge sous la main.
- Hors périmètre : toute fonction nouvelle, tout changement de disposition des écrans, le code Rust (sauf l'intégration de la police dans la page de tchat), les animations de scène et l'alerte de sub.
- Échec à éviter : une régression visible sur un écran déjà validé par l'utilisateur (fiche de scène, mixeur, panneau des profils, bande des scènes, contour rouge et halo de la scène choisie, touche On/Off du mixeur).
- Échec à éviter : une couche d'abstraction. Pas de préprocesseur, pas de fichier de jetons partagé par un mécanisme de build nouveau, pas de bibliothèque d'animation. Du CSS et le TypeScript existant.

## Approches

1. Tout en un seul lot. Écarté : la revue par captures devient impossible, et une régression ne se rattache plus à une cause.
2. Composant par composant, chacun avec ses jetons. Écarté : c'est la méthode qui a produit la divergence.
3. Retenue : trois lots successifs, une version publiée par lot. A, les fondations, sans changement voulu d'apparence au-delà des écarts listés. B, les composants. C, la sensation et la stabilité. Chaque lot s'arrête après sa version pour relecture des captures.

## Règles communes aux trois lots

- Partir de l'arbre tel qu'il est après le lot « Retouches après test » (ascenseurs, débordements, touche On/Off). Les jetons `--ok` et `--on-ok` existent déjà.
- Tests d'abord, un commit par lot, push, CI complète, version vérifiée en ligne, rapport, arrêt.
- Respecter le style du fichier (une règle par ligne), ne rien « améliorer » hors périmètre.
- Chaque ligne modifiée se rattache à une règle de ce document.
- Captures avant et après, mêmes données, mêmes dimensions : PC 1440 x 900, iPad 1024 x 1366, iPhone 390 x 844. Vues : fenêtre principale avec fiche de scène ouverte, panneau des profils, menu Paramètres, mixeur à quatre tranches (deux On, deux Off), vue Flux, page de tchat claire et sombre.
- Ne jamais deviner la prise en charge d'une fonction CSS : la vérifier (MDN ou caniuse) pour WebView2 et pour Safari d'iOS, et prévoir un repli sans animation.

## Lot A : fondations

### A1. Rayons

Quatre rayons, plus la pilule et le cercle.

| Jeton | Valeur | Usage |
| --- | --- | --- |
| `--r-1` | 4px | petites marques : numéro de scène, touche, jaquette, vignette, capuchon, anneau de focus, bloc de la toile |
| `--r-2` | 8px | lignes, options de menu, boutons de scène, boîtes de la toile |
| `--r-3` | 12px | surfaces flottantes, champs sur plusieurs lignes, boutons contenant une vignette |
| `--r-4` | 16px | volets et cartes de dialogue |
| `--r-pilule` | 999px | pastilles, tags, champs à une ligne, interrupteurs, bandeaux d'avis, traits de moins de 8 px d'épaisseur |

Correspondance des valeurs actuelles : 2, 3 px (traits) vers pilule ; 3 px (bloc), 4, 5, 6 px vers `--r-1` ; 8, 10 px vers `--r-2` ; 12, 14 px vers `--r-3` ; 16, 20 px (carte) vers `--r-4` ; 15, 20 (champ de recherche), 22, 999 px vers pilule ; un carré de 20 px à rayon 10 est un cercle, donc 50 %.

Concentricité : quand une forme arrondie en contient une autre, rayon intérieur = rayon extérieur moins la marge. Menu de rayon 12 et de marge 4 : options de rayon 8. Si une marge existante casse la règle, c'est la marge qui s'ajuste, de 2 px au plus ; sinon le signaler dans le rapport.

### A2. Texte

Sept tailles (six d'interface et une pour les grands chiffres), trois graisses.

| Jeton | Valeur | Usage |
| --- | --- | --- |
| `--t-1` | .6875rem | graduations du mixeur |
| `--t-2` | .75rem | étiquettes, numéros, valeurs en dB |
| `--t-3` | .8125rem | pastilles, tags, détails, notes |
| `--t-4` | .875rem | texte courant de l'interface |
| `--t-5` | 1rem | titres de volet, noms, titre de l'application |
| `--t-6` | 1.25rem | durée du direct, valeurs de la vue Flux |
| `--t-7` | 1.75rem | grands chiffres |

Correspondance : 12px et .75rem vers `--t-2` ; .9375rem vers `--t-4` ; 1.125rem vers `--t-5` ; 1.375rem vers `--t-6` ; 1.625rem et 2rem vers `--t-7`.

Graisses : 400 (texte), 500 (libellés et commandes), 650 (titres et valeurs). 550 devient 500 ; 600, 700 deviennent 650.

Exceptions nommées, à inscrire telles quelles dans le test : `font-size: 0` (libellé masqué), les textes dessinés dans une vignette ou sur la toile (tailles en `clamp()` et en unités de conteneur, lettres de jaquette), l'enseigne ON AIR (graisse 800, largeur 125 %).

### A3. Couleurs

Aucune couleur littérale (`#…`, `rgb()`, `rgba()`, `hsl()`) hors de `:root`, dans `main.css` comme dans `chat.css`. Exception : les valeurs de `mask` et `-webkit-mask`, où le noir est un masque et non une couleur.

Jetons à créer dans `:root` (valeurs de `main.css` ; la page de tchat garde ses valeurs claires et sombres) :

| Jeton | Valeur | Remplace |
| --- | --- | --- |
| `--text-3` | #8a9199 | #8a9199, #7d848c (pictos, graduations) |
| `--line-2` | #5b6169 | #5b6169, #565b62, #5a5f66, #70767d (filets appuyés, points, poignée) |
| `--blanc` | #fff | #fff |
| `--creux` | #0f1011 | #0f1011, #0c0d0e (pistes et fonds en creux) |
| `--capuchon`, `--capuchon-2`, `--capuchon-ombre` | #f4f5f6, #c9ccd1, #17181a | le dégradé du capuchon de curseur |
| `--danger-clair` | #ffb4ab | texte du bouton de direct à l'antenne |
| `--ombre-flottante` | `0 16px 40px` noir à 40 % | les ombres portées de menu |
| `--ombre-levee` | `0 18px 40px` noir à 55 % | l'objet soulevé pendant un glisser |

Les teintes transparentes d'une couleur nommée s'écrivent `color-mix(in srgb, var(--accent) 16%, transparent)` et non en `rgba()`. Les palettes d'illustration (jaquettes de remplacement, aperçus de source sur la toile, trame des vignettes) deviennent des jetons nommés par usage (`--jaq-1-fond`, `--jaq-1-texte`, `--apercu-ecran-1`…), sans changer une seule valeur. `#a98bff` écrit en dur devient `var(--accent)`.

Critère : le rendu ne change pas, sauf la fusion des gris listés ci-dessus.

### A4. Mouvement

| Jeton | Valeur | Usage |
| --- | --- | --- |
| `--dur-appui` | .1s | retour d'appui |
| `--dur-etat` | .15s | changement d'état, survol, interrupteur, dépôt |
| `--dur-surface` | .2s | encoche, surfaces, ON AIR |
| `--ease-out` | cubic-bezier(.23, 1, .32, 1) | tout ce qui entre, sort ou répond |
| `--ease-in-out` | cubic-bezier(.77, 0, .175, 1) | ce qui se déplace à l'écran |

Correspondance : .12s vers `--dur-etat` ; .25s vers `--dur-surface`. Chaque transition nomme ses propriétés, sa durée et sa courbe par jeton. Jamais `transition: all`, jamais `ease-in`. Les boucles (indicateur de chargement, pouls du point de durée) gardent leur durée propre et `linear` ou `ease-in-out` écrit en clair.

### A5. Icônes

Une grille, une épaisseur : toutes les icônes d'interface en `viewBox="0 0 20 20"`, trait de 1.6, extrémités et jonctions rondes, épaisseur posée par une seule règle CSS et non par attribut. Les onze icônes en grille 24 sont ramenées en grille 20 par mise à l'échelle des tracés (facteur 20/24), puis contrôlées à l'œil sur capture agrandie. Hors règle : le logo, les illustrations de vignette et les glyphes pleins.

### A6. Hauteurs de commande

Trois paliers : 28, 36, 44 px.

| Jeton | Souris | Tactile (`pointer: coarse`) | Usage |
| --- | --- | --- | --- |
| `--h-compact` | 28px | 36px | pastilles, tags, état du flux |
| `--h` | 36px | 44px | boutons, lignes, options, champs à une ligne |

Les variables existantes (`--btn-h`, `--rang-h`, `--pf-rang`, `--pf-tag`, `--pastille-h`, `--pf-ico`) se définissent à partir de ces deux jetons. Correspondance : 30 vers 28 ; 32 (tactile) vers 36 ; 40 vers `--h`. La zone de clic reste d'au moins 44 x 44 par le pseudo-élément existant.

Restent hors palier, car ce ne sont pas des commandes simples : le bouton de catégorie qui contient une jaquette (52), le champ de titre sur plusieurs lignes, les en-têtes et bandeaux de structure.

### A7. Police de la page de tchat

La page de tchat adopte Archivo, comme l'application : la police serif des titres et Inter disparaissent, les titres passent en graisse 650. La page étant servie d'un seul bloc (`crates/chat-server/src/page.html`, CSP `font-src data:` déjà en place), le sous-ensemble latin d'Archivo variable est intégré en `data:`. Indiquer dans le rapport le poids ajouté à la page. `font-display: block`, comme la fenêtre principale. Les empreintes de la CSP sont recalculées par le mécanisme existant.

Les échelles A1, A2, A4 et A6 portent les mêmes noms et les mêmes valeurs dans `chat.css`. Un test compare les deux `:root`.

### Tests du lot A

Tests statiques sur les deux feuilles de style, avec la liste d'exceptions écrite dans le test :

1. Aucune couleur littérale hors `:root` (hors masques).
2. Tout `border-radius` vaut `0`, `50%`, `inherit` ou un jeton `--r-*` (ou `--btn-r`, lui-même dérivé).
3. Toute taille de texte est un jeton `--t-*`, hors exceptions nommées.
4. Toute graisse vaut 400, 500 ou 650, hors enseigne ON AIR.
5. Toute transition utilise `--dur-*` et `--ease-*` ; aucune `transition: all`.
6. Les jetons d'échelle sont identiques dans `main.css` et `chat.css`.

Tests mesurés dans le rendu :

7. Toutes les icônes d'interface ont la même boîte de vue et un trait rendu de 1.6 px.
8. Hauteurs mesurées des boutons, pastilles, lignes et options : 28 ou 36 à la souris, 36 ou 44 au tactile.
9. Concentricité mesurée sur les menus : rayon de l'option = rayon du menu moins la marge.
10. La page de tchat rend son texte en Archivo (`document.fonts.check`).
11. Les tests existants passent, en particulier le contour et le halo de la scène choisie, la largeur égale de la touche On/Off et les débordements du lot précédent.

Rapport du lot A : tableau des écarts visibles voulus (avant, après, règle), et toute correspondance qui dégrade un écran, avec capture.

## Lot B : composants

### B1. Marche et arrêt

Tranché par l'utilisateur le 2026-12-13 : le mixeur garde une touche On/Off (verte allumée, rouge allumée), les calques gardent l'interrupteur. Rien à unifier, ne pas y toucher.

### B2. Interrupteur

Un seul dessin pour l'application et la page de tchat : piste en pilule, bouton rond à 2 px du bord, mêmes couleurs par jeton, même transition (`translate` et `background-color`, `--dur-etat`, `--ease-out`). Taille : 34 x 20 à la souris, 48 x 28 au tactile. La page de tchat passe donc de 52 x 32 à 48 x 28. Zone de clic d'au moins 44 x 44.

### B3. Choix dans Paramètres

Caméra et Micro prennent la pastille à encoche déjà utilisée par Vocal : même hauteur (`--h-compact`), même ellipse sur un nom long, nom complet dans `title`, encoche qui pivote à l'ouverture. Les commandes gardent leur place dans le menu.

### B4. Surface flottante

Une seule construction pour `.popover`, `.pf-menu`, la liste des catégories et les menus de pastille : fond `--surface`, filet d'un pixel `--line`, ombre `--ombre-flottante`, rayon `--r-3`, marge intérieure de 4 px pour un menu d'options (options de rayon `--r-2`, hauteur `--h`, écart de 2 px), marge de 16 px pour un panneau de contenu. La flèche des menus flottants est conservée. Les menus qui défilent le font sans ascenseur visible, avec le fondu de bord du lot précédent.

### B5. Curseur

Les curseurs d'image de la webcam prennent le capuchon et la piste du mixeur, en version horizontale : mêmes jetons (`--capuchon*`, `--creux`), même rayon, même anneau de focus. Ils restent des `input type="range"` natifs : clavier, tactile et stylet inchangés.

### B6. Monter et Descendre

Des flèches droites (trait vertical et pointe) remplacent les chevrons, réservés au dépliage. Même boîte, même trait que le reste des icônes.

### Tests du lot B

1. Interrupteur : dimensions, rayon et couleurs calculées identiques sur les deux pages, à la souris et au tactile.
2. Paramètres : Caméra, Micro et Vocal ont la même hauteur, le même rayon et la même structure ; un nom de périphérique long reste dans sa pastille.
3. Surfaces flottantes : fond, filet, ombre et rayon calculés identiques sur chaque menu ouvert.
4. Curseurs : capuchon de mêmes dimensions et de même fond dans le mixeur et dans Image ; les flèches du clavier changent toujours la valeur.
5. Monter et Descendre : le tracé n'est plus celui de l'encoche ; l'état éteint aux extrémités est conservé.

## Lot C : sensation et stabilité

### C1. Retour d'appui

Tout ce qui se presse répond dès l'appui (`:active`), en `--dur-appui` :

- boutons, tuiles de scène, pastilles, tags, touches : `scale: .97` ;
- lignes pleine largeur (calque, profil, option de menu) : teinte de fond, sans changement d'échelle ;
- interrupteur : le bouton rond passe à `scale: .92`.

Rien pour un élément désactivé. Sous « réduire les animations », la teinte reste, l'échelle disparaît.

### C2. Menus

Les surfaces flottantes s'ouvrent en fondu avec un agrandissement de .97 à 1 depuis le bouton d'origine (`transform-origin` posé sur le déclencheur) : 150 ms à l'ouverture, 100 ms à la fermeture, `--ease-out`.

- Par transition, jamais par `@keyframes` : un second clic pendant l'ouverture referme depuis l'état courant, sans saut.
- Aucun clic bloqué : le menu qui se ferme passe en `pointer-events: none` dès le début, et l'état logique change au clic, pas à la fin de l'animation.
- Un menu ouvert au clavier s'affiche sans animation.
- Sous « réduire les animations » : fondu seul.
- Si le moteur ne sait pas animer l'entrée d'un élément masqué, le menu s'affiche d'un coup, comme aujourd'hui.

### C3. Dépliage d'une ligne de calque

Le contenu déplié apparaît en fondu (`--dur-etat`). La hauteur n'est pas animée.

### C4. Glisser des calques

Aux extrémités de la liste, la ligne tenue résiste au lieu de buter : au-delà de la borne, déplacement = `d * h * .55 / (h + .55 * |d|)`, avec `h` la hauteur de la liste. Le suivi au pixel près, l'écriture directe de `transform` et la capture du pointeur restent tels quels. Au lâcher hors borne, retour par la transition de dépôt existante.

### C5. Feuille de modération de la page de tchat

- Entrée et sortie symétriques, par transition : `cubic-bezier(.32, .72, 0, 1)`, 400 ms à l'entrée, 300 ms à la sortie ; le fond suit la même progression.
- En bas d'écran (moins de 700 px de large) : la feuille se tire vers le bas par sa poignée et son en-tête. Suivi 1:1 par écriture directe de `transform`, capture du pointeur, un seul doigt, aucune transition pendant le contact, résistance vers le haut. Au lâcher : fermeture au-delà de 40 % de la hauteur ou d'une vitesse de 0,11 px/ms, sinon retour rapide. L'opacité du fond dérive de la position de la feuille.
- En carte centrée (700 px et plus, donc l'iPad) : fondu et agrandissement de .97 à 1, pas de geste.
- Les boutons de la feuille ne déclenchent jamais le geste. `touch-action: none` sur la seule zone de prise.
- Fermeture par le fond, par Échap et par le bouton conservée. Sous « réduire les animations » : fondu seul, le geste reste.

### C6. Séparateur des volets

Son état de survol passe sous `@media (hover: hover) and (pointer: fine)`.

### C7. Mixeur à largeur fixe

Une tranche a la même largeur et la même position, que Musique soit présente ou non : colonnes de largeur fixe calées au début, dimensionnées pour que quatre tranches tiennent dans la largeur minimale du volet et sur un iPhone de 390 px. L'espace libre va à la fin. La touche On/Off, le curseur et le vumètre de Micro, Jeu et Vocal ne bougent pas d'un pixel quand une scène ajoute ou retire Musique.

### C8. Champs de saisie

16 px au tactile (`pointer: coarse`) pour tout `input`, `textarea` et `select`, dans l'application et sur la page de tchat. Taille de l'échelle à la souris. Jamais de blocage du zoom.

### C9. Socle tactile

Une seule règle de base par page, à la place des déclarations posées classe par classe : surbrillance de toucher supprimée, `-webkit-text-size-adjust: 100%`, `touch-action: manipulation` sur les commandes, texte non sélectionnable sur les commandes seulement. Les déclarations redondantes que ce socle rend inutiles sont retirées ; les `touch-action` propres aux gestes (glisser, curseurs, séparateur) restent.

### C10. Couleur de barre de la page de tchat

Deux `meta name="theme-color"`, une par apparence, à la couleur du haut de la page.

### Tests du lot C

1. Chaque famille pressable a un état `:active` calculé différent du repos ; aucun pour un élément désactivé.
2. Menu : ouverture, puis second clic à 50 ms ; le menu finit fermé, l'opacité relevée image par image ne saute pas, un clic sur la page pendant la fermeture atteint sa cible.
3. Menu ouvert au clavier : visible à l'image suivante, sans transition.
4. Glisser d'un calque 120 px au-delà de la dernière place : la ligne dépasse la borne de moins de 120 px et de plus de 0, puis revient.
5. Feuille : entrée puis fermeture immédiate, pas de saut ; tirée de 50 % puis lâchée, elle se ferme ; tirée de 10 % lentement, elle revient ; un appui sur un bouton de la feuille ne la déplace pas.
6. Mixeur : rectangles de Micro, Jeu et Vocal identiques avec et sans Musique, à 1440 et à 390 px de large.
7. Champs : 16 px calculés en émulation tactile.
8. Aucun `:hover` hors d'une requête `hover: hover`.
9. Les tests existants passent.

## Ce qui reste à juger sur appareil

La sensation des appuis, la vitesse des menus, la résistance du glisser et le geste de la feuille ne se valident pas sur capture : ils sont à essayer au doigt sur l'iPad et l'iPhone, et à la souris sous Windows.

## Laissé à l'exécutant

- Le nom exact des jetons d'illustration.
- La technique d'animation d'entrée des menus, dans les contraintes de C2.
- La largeur exacte d'une tranche, dans les contraintes de C7.
- L'ordre des modifications à l'intérieur d'un lot.

## Décisions de l'utilisateur après le lot A (2026-12-14, v0.1.90)

- Le texte des messages de la page de tchat reste à 16 px (`--t-5`). Pas de taille de lecture à part.
- Le texte courant de l'application reste à 14 px (`--t-4`).
- Ajout au lot B : vérifier que le titre « StreamLight » de l'en-tête iPhone tient dans sa boîte (il dépassait de 17 px avant le lot A) ; s'il dépasse encore, le contenir sans changer sa taille ni déplacer les commandes voisines.

## Corrections en tête du lot C (relecture du lot B, v0.1.91)

- Curseurs d'Image : le capuchon est posé dans le sens de la course (40 x 22, bande de prise horizontale). Sur un curseur horizontal, il se tourne d'un quart de tour : 22 de large sur 40 de haut, bande de prise verticale, centré sur la piste, mêmes jetons que le mixeur. Le curseur reste un `input type="range"` natif.
- Ligne de calque au toucher (iPad) : l'interrupteur de 48 px touche le bord droit du fond de la ligne. Rétablir la même marge à droite qu'à la souris, sans réduire l'interrupteur ni sa zone de clic de 44 x 44.

## Décisions de l'utilisateur sur le lot C (2026-12-14)

- C7 abandonné. Fixer la largeur des tranches imposait la disposition compacte du mixeur à deux et trois tranches sur PC (capuchons réduits, sous-titres coupés, vide à droite). L'utilisateur préfère l'allure validée : les tranches gardent leur largeur fluide d'avant le lot C et se resserrent quand Musique apparaît.
- Le test existant « get_status en échec au démarrage » peut être corrigé : son horloge simulée part de l'instant d'installation et dépasse la seconde attendue quand la machine est chargée. La pause se cale sur l'instant courant de la page (`Date.now()` + 1 s) ; les assertions ne changent pas. Fragilité du banc de test, consignée comme telle.
