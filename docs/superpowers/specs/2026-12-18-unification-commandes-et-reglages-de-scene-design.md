# Unification des boutons, des menus et des réglages de scène

Date : 18 décembre 2026. Maquette validée par l'utilisateur : https://claude.ai/artifact/58Xgyst5wEefZjhCK6Nch4 (planches « Après : réglages de la scène », « Après : calque Texte déplié », « Composants unifiés », « Après : barre du haut et Paramètres »).

## Intention

Constat de l'utilisateur sur la v0.1.130 : les réglages de la scène paraissent désordonnés, perdent de la place, et on ne comprend pas pourquoi certains calques se réordonnent et d'autres non. Les boutons et menus déroulants ne se ressemblent pas d'une zone à l'autre.

But : un seul vocabulaire de commandes dans toute l'interface principale, des lignes de calques alignées sur une grille fixe, une règle d'ordre lisible à l'œil, et chaque réglage à un seul endroit.

## Non-objectifs

- Aucun changement du moteur, des commandes Tauri (`src-tauri/src/commands.rs` garde exactement 60 commandes), ni du format des scènes enregistrées.
- Pas de nouvelle police ni image dans le dépôt.
- Les effets de bord en petite fenêtre du lot précédent ne font pas partie de ce lot.
- Le tchat iPad et la fenêtre Résultat détachée ne changent pas.

## Approches considérées

1. **Retenue : résumé en lecture seule sur la ligne, réglages dans le panneau déplié.** Une seule façon de régler chaque chose, des lignes toutes identiques.
2. Garder les pastilles modifiables sur la ligne et seulement les aligner. Écartée : deux endroits pour un même réglage (pastille et panneau), et les lignes restent de largeurs variables.
3. Panneau latéral d'inspecteur pour le calque choisi. Écartée : prend la place que l'utilisateur veut récupérer.

## 1. Composants communs

Toutes les commandes utilisent le composant `.btn` existant (pilule, cahier des charges design) :

| Élément | Règle |
| --- | --- |
| Hauteur | 36 px (`--h`) dans la barre du haut ; 28 px (`--h-compact`) dans les panneaux, les listes et le menu Paramètres. |
| Variantes | Principal (seul « Démarrer le direct »), secondaire, discret, destructif. Rien d'autre. |
| Menu déroulant | Bouton secondaire : libellé à gauche, chevron (encoche) à droite. Ouvert : chevron tourné de 180°, contour `inset 0 0 0 1px var(--accent)`, `aria-expanded="true"`. Le menu s'ouvre sous son bouton, au moins aussi large que lui ; l'option active porte `aria-selected="true"` et une coche. |
| Bascule | Le dessin actuel de `.calque-interrupteur` (piste 36 × 20), zone de toucher de 44 px. |
| Champ | Hauteur 28 px, unité à l'intérieur (« 54 px »), couleur : pastille + code hexadécimal dans le même champ. |
| Groupe de boutons | Inchangé (Style G I S, Alignement). |
| État | Point coloré + texte, jamais un bouton (« Twitch connecté », « Reconnexion requise »). |

Les menus déroulants concernés : profil, Paramètres, Caméra, Micro, Vocal, Format, Musique, Transition, Thème, Durée, Police, Ajouter un calque.

## 2. Barre du haut

Ordre et places inchangés : profil, Paramètres, Démarrer le direct.

- `#twitch-etat` (profil) devient un bouton secondaire de 36 px avec son point d'état et un chevron à droite.
- `#connexion-bouton` devient secondaire 36 px.
- `#reglages-bouton` : secondaire 36 px (déjà), chevron et contour selon la règle des menus déroulants.
- `#direct` ne change pas (variante principale et ses états).

## 3. Menu Paramètres (`#reglages-panneau`)

Largeur d'environ 28rem. `#maj-ligne` reste en tête quand une mise à jour est disponible. Le reste se range en quatre rubriques, chacune avec un petit titre (`--t-2`, `--text-3`), séparées par un filet :

| Rubrique | Lignes |
| --- | --- |
| Sources | Caméra, Micro, Vocal |
| Diffusion | Format, En pause |
| Appareils | Stream Deck, iPad |
| Application | Mise à jour |

Chaque ligne : libellé à gauche, réglage dans une colonne fixe de 15rem (240 px), alignée d'une ligne à l'autre.

- Caméra, Micro, Vocal, Format : menus déroulants de 28 px pleine colonne ; `#format-raison` reste sous le bouton.
- En pause : `#pause-muet` devient une bascule (`role="switch"`, `aria-checked`) suivie du texte « Couper le micro » ; même appel qu'aujourd'hui.
- Stream Deck : `#raccourcis-dossier` en secondaire 28 px, « Ouvrir le dossier ».
- iPad : le QR (au moins 112 px de côté, pour rester lisible par l'appareil photo de l'iPad), à sa droite l'adresse et `#ipad-copier` en secondaire 28 px. La légende « Ou saisissez cette adresse dans Safari sur l'iPad » est retirée. `#ipad-etat` s'affiche à la place du détail quand le tchat iPad n'est pas joignable.
- Mise à jour : `#maj-chercher` en secondaire 28 px, « Rechercher une mise à jour » ; `#maj-resultat` dessous, dans la colonne du réglage. Le libellé de la ligne est « Version 0.1.x » si l'interface connaît déjà la version, sinon « Mise à jour » (pas de nouvelle commande pour l'obtenir).

## 4. Réglages de la scène

### 4.1 En-tête

Inchangé (touche, nom, crayon, menu « … »).

### 4.2 Calques

Titre « Calques » suivi, sur la même ligne, de la légende « Du premier plan au fond. Les calques épinglés gardent leur place. » (`--t-3`, `--text-3`).

**Grille de chaque rang**, identique pour tous : `20px 20px minmax(0, 1fr) auto 44px 28px`, soit poignée ou épingle, icône, nom, résumé, bascule, chevron. Le chevron passe en dernière colonne (il est aujourd'hui avant la bascule). Le résumé est limité en largeur et coupé par une ellipse.

**Plus aucune pastille sur un rang.** Les seules commandes d'un rang sont la poignée, le bouton du nom, la bascule et le chevron. Le résumé est un texte en lecture seule (`.calque-detail`).

**Ordre et épinglage :**

- Tchat et Alerte de sub restent en tête, Fond reste en dernier, dans l'ordre actuel. Ils portent une épingle en colonne 1 : pictogramme `role="img"`, `aria-label` « Épinglé au premier plan » ou « Épinglé au fond », non focalisable, couleur `--line-2`.
- Les autres calques gardent leur poignée et le réordonnancement actuel (glisser, flèches au clavier).
- Musique et Transition quittent la liste (voir 4.4).

**Résumés :**

| Calque | Résumé |
| --- | --- |
| Tchat | « Toutes les scènes » |
| Alerte de sub | « Reconnexion requise » en `--warn` précédé d'un point `--warn` ; sinon « Non installée » si l'alerte manque ; sinon « Toutes les scènes » |
| Texte | « <police> · <taille> px » |
| Compte à rebours | « <n> min » |
| Fond | nom du thème, puis « · <enchaînement> » pour Faisceau |
| Écran, Webcam | « Miroir » quand le miroir est actif, sinon rien |

**Panneaux dépliés.** Tout rang qui a des réglages se déplie, Alerte de sub compris (elle devient dépliable). Grille du panneau : libellé de 88 px, puis le réglage. Chaque réglage n'existe qu'ici :

- Alerte de sub : `#alerte-tester` (« Tester l'alerte », secondaire 28 px) et, si la reconnexion est requise, `#alerte-reconnecter` (« Reconnecter Twitch », secondaire 28 px au contour `--danger` comme aujourd'hui). Le comportement de « Tester » ne change pas (inactif quand l'alerte est coupée ou absente).
- Compte à rebours : ligne « Durée », menu déroulant (le bouton garde la classe `pastille-duree`), même liste de durées.
- Fond : ligne « Thème », `#theme-bouton` en menu déroulant pleine colonne, même menu (thèmes, Enchaînement, import).
- Texte, comme la planche « calque Texte déplié » : « Texte » (zone de saisie pleine largeur) ; « Police » (menu déroulant) et « Taille » (champ de 96 px, « px » dedans) sur la même ligne ; « Style » (G I S) et « Alignement » (trois segments) sur la même ligne ; « Couleur » (pastille + hexadécimal). Pied : `#outil-supprimer` « Supprimer le calque », bouton discret en couleur `--danger-texte`, aligné à gauche.
- Écran, Webcam : « Miroir » en bascule, puis « Supprimer le calque ».
- Tchat : contenu actuel, remis sur la même grille.

Quand le panneau est trop étroit pour deux réglages côte à côte, chaque paire passe sur deux lignes.

Les rangs masqués gardent leur opacité réduite.

### 4.3 Ajouter un calque

Les cinq pilules de `#ajouter` sont remplacées par un seul bouton `#ajouter-bouton`, secondaire 28 px : « + », « Ajouter un calque », chevron. Il ouvre un menu (`role="menu"`, dans `#couche-menus`) qui contient, dans cet ordre, les options `#ajouter-ecran`, `#ajouter-webcam`, `#ajouter-texte`, `#ajouter-chrono`, `#ajouter-fond` (mêmes identifiants, `role="menuitem"`).

Une option dont le calque existe déjà (Écran, Webcam, Fond) est `aria-disabled="true"` et affiche « déjà dans la scène » à droite. Choisir une option ferme le menu et fait exactement ce que faisait la pilule.

### 4.4 Section Scène

Sous les calques et le bouton d'ajout : un filet, puis le titre « Scène » et la légende « Ce qui n'est pas un calque. » Deux lignes en grille `20px minmax(0, 1fr) minmax(0, 17rem)` (icône, libellé, menu déroulant) :

- **Musique** : `#musique-bouton` affiche le fichier ou « Aucune » ; même menu qu'aujourd'hui (Aucune, fichiers, Ouvrir le dossier des musiques). Plus de bascule : « Aucune » retire la musique, comme aujourd'hui.
- **Transition d'entrée** : `#transition-bouton`, même menu (Aucune comprise).

Musique masquée (scènes anciennes, élément Music en `visible: false`) : le menu affiche « Aucune » ; choisir un fichier l'enregistre et le rend visible ; « Aucune » le retire. Pas de migration des fichiers de scène.

La liste des calques reste la seule zone qui défile (avec ses fondus) ; le bouton d'ajout et la section Scène restent visibles dessous.

## 5. Accessibilité et saisie

- Zones de toucher de 44 px pour la poignée, la bascule, le chevron et les boutons de 28 px.
- Focus visible partout ; Échap ferme le menu ouvert et rend le focus à son bouton.
- Aucune commande révélée seulement au survol.
- Souris, tactile et stylet : mêmes gestes qu'aujourd'hui.

## 6. Tests

Autorisation de l'utilisateur : adapter les tests existants qui visent les éléments modifiés (main.spec.ts surtout, et si besoin faisceau-ui, sensation, fondations, composants). Aucun autre test existant ne change. Les identifiants actuels sont conservés pour en casser le moins possible.

Nouveaux tests, écrits avant le code :

1. Grille : sur tous les rangs, le début du nom, la bascule et le chevron ont la même abscisse (à 0,5 px près) ; le chevron est le dernier élément du rang.
2. Épingle sur Tchat, Alerte et Fond (`role="img"`, non focalisable) ; poignée sur les autres calques.
3. Aucun `.pastille-bouton` dans un `.calque-ligne`.
4. Résumés de chaque type de calque (tableau 4.2), dont l'état « Reconnexion requise ».
5. Alerte de sub dépliable ; `#alerte-tester` dans son panneau.
6. Ajouter : un seul bouton ; menu de cinq options ; Écran, Webcam et Fond désactivés quand présents ; choisir Texte ajoute un calque texte.
7. Section Scène : Musique et Transition en menus, sans bascule ; « Aucune » retire la musique ; une musique masquée s'affiche « Aucune » et choisir un fichier la rend visible.
8. Barre du haut : profil, Paramètres et Démarrer le direct font 36 px de haut ; à l'ouverture de Paramètres, chevron tourné et contour accent.
9. Paramètres : quatre rubriques ; les réglages commencent à la même abscisse ; `#pause-muet` est une bascule qui change d'état au clic.
10. Panneau Texte à la largeur par défaut : Police et Taille sur la même ligne, Style et Alignement sur la même ligne.

## 7. Laissé au constructeur

La structure DOM et CSS exacte, les noms des nouvelles classes, la façon de poser les menus déroulants dans les panneaux, et le seuil de largeur où les paires passent sur deux lignes.
