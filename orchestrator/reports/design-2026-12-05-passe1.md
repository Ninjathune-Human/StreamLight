# Revue de design, passe 1 (2026-12-05)

Captures examinées : ui/screenshots/main (PC 1440x900 clair, iPad portrait et paysage sombres, iPhone une seule capture) et ui/screenshots/chat (iPad portrait et paysage). Aucune capture iPhone du tchat, ni du menu Ajouter sur iPhone, ni de PC pour le tchat : ces cas sont non évalués.

## Tableau des notes

| Contrainte | Note | Justification vérifiable |
|---|---|---|
| Sobriété, élégance, minimalisme | 8 | Fond crème ou noir chaud, un seul accent, aucun ornement (main-desktop-repos.png) ; le titre Fraunces et la palette sont cohérents entre PC et iPad. |
| Typographie | 8 | Hiérarchie nette Fraunces (titre) puis Inter, rubrique MIXEUR en petites capitales espacées, valeurs en chiffres tabulaires (main-desktop-direct-stats.png) ; le texte d'aide 14 px en gris moyen est un peu pâle sur fond crème. |
| Une fonction à un seul endroit | 8 | Démarrer/Arrêter le direct n'existe que dans l'en-tête, Supprimer et Ajouter que sous l'aperçu ; le QR iPad n'a qu'une entrée (main-desktop-ipad-avertissement.png). |
| Minimum de boutons et de clics | 8 | Cinq scènes, Statistiques et iPad repliés par défaut, deux curseurs ; aucune commande superflue visible (main-ipad-paysage-repos.png). |
| Encoche sur chaque menu déployable, état lisible | 6 | Les chevrons tournent bien (Statistiques haut/bas, Options, Ajouter), mais le panneau déployé lui-même n'a ni encoche ni ancrage visuel : sur iPad portrait il se superpose aux curseurs et coupe "Compte à rebours" (main-ipad-menu-ajouter.png), et sur PC il sort de la fenêtre, seul "Texte" est visible (main-desktop-menu-ajouter.png). |
| Même place d'une commande dans tous les modes | 6 | Ajouter, Supprimer, scènes et chevrons sont stables entre PC et iPad ; sur iPhone le bouton Démarrer passe en pleine largeur sur une 2e ligne, "Twitch connecté" devient un menu "Se connecter à Twitch", et le titre est coupé sur deux lignes (iphone-selection.png), donc l'en-tête ne garde pas la place du PC. |
| Souris, tactile, stylet | 6 | Cibles de 44 px, survol limité à (hover: hover), poignées de 44 px ; mais sur iPhone les poignées de l'élément Webcam sont décalées de l'élément et sortent du cadre (iphone-selection.png), ce qui rend le redimensionnement inutilisable ; menu Ajouter coupé sur PC. |
| Badges et emotes Twitch uniquement | 8 | Seuls des carrés de badges et d'emotes précèdent ou suivent les pseudos, aucun avatar, aucune monétisation (ipad-paysage-options-ouvertes.png) ; ce sont des gabarits colorés, pas de vraies images, donc l'évaluation porte sur la structure. Le tchat n'a pas été capturé sur PC ni iPhone. |

## Corrections (notes inférieures à 8)

### 1. Encoche et débordement du menu Ajouter (note 6)

Fichier : ui/src/main/main.css, sélecteur du panneau (#ajouter-menu, qui hérite de .popover).
- Ancrer le panneau à son bouton : ajouter `#ajouter-menu::before` (triangle 10 px, clip-path polygon(50% 0,100% 100%,0 100%), fond var(--surface), placé en inset-block-start: -6px, inset-inline-start: 22px), même motif que `.avert`.
- Éviter la sortie de fenêtre et le recouvrement des curseurs : ouvrir le panneau vers le haut pour cette rangée (`#ajouter-menu { inset-block-start: auto; inset-block-end: calc(100% + 8px); }`) et l'encoche en bas (`inset-block-end: -6px`, polygone inversé), ou bien lui donner `position: static` dans le flux. Le `z-index: 20` de .popover doit rester supérieur aux curseurs.
- Même encoche pour les panneaux Statistiques et iPad si on les passe en panneau flottant ; sinon les laisser en flux, déjà lisibles.

### 2. En-tête iPhone (note 6)

Fichier : ui/src/main/main.css, bloc `@media (max-width: 640px)`.
- Garder la grille de l'en-tête à trois éléments dans le même ordre que sur PC : remplacer `.entete { grid-template-columns: 1fr auto; }` et `.btn-direct { grid-column: 1 / -1; inline-size: 100% !important; }` par une seule ligne (`.entete { grid-template-columns: 1fr auto auto; }`, `.btn-direct { inline-size: auto; }`), et réduire `.titre` à 1.375rem avec `white-space: nowrap`.
- Si la largeur manque, le libellé passe à "Démarrer" sur iPhone via le texte du bouton, sans changer sa position ; l'état Twitch doit rester une pastille à la même place (ne pas le convertir en menu déroulant sur iPhone seul).

### 3. Poignées d'édition sur iPhone (note 6)

Fichiers : ui/src/main/main.css (.poignee, .item[data-petit="true"]) et ui/src/main/geometry.ts.
- Sur la capture, l'élément fait environ 80 x 50 px et le seuil `data-petit` décale les poignées de `var(--poignee)` (44 px) vers l'extérieur, hors du cadre. Corriger : sous 640 px, mettre `--poignee: 32px` et n'appliquer le décalage `data-petit` qu'aux trois poignées utiles (coins se, sw et milieux e, w), en gardant la zone de toucher à 44 px par `::before` plutôt que par la taille de la poignée.
- Vérifier que la poignée reste à l'intérieur de `.scene-zone` (son `padding: 22px 30px` sur iPhone est trop petit pour un décalage de 44 px : utiliser `padding: calc(var(--poignee) + 6px)`).

Toutes les notes >= 8 : non
