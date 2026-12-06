# Reprise « Régie » : audit et proposition

Statut : approche A, place d'ON AIR, ordre des lots et thème sombre seul validés par l'utilisateur le 2026-12-06. Maquette de référence : artboard « Régie, évolution », validée le 2026-12-06 avec le moniteur de la première version (section 3.6).
Maquette interactive : canvas « StreamLight : reprise Régie » (artboard « Régie, fenêtre PC »).
Base auditée : commit 53debbc, testé par l'utilisateur sous Windows (construction 35).

## 1. Défauts signalés au test

| Défaut | Cause lue dans le code | Remède |
|---|---|---|
| Le compte à rebours ne part pas au lancement du direct | `Countdown` ne stocke qu'une échéance absolue (`crates/core/src/countdown.rs`), fixée au lancement de l'application ou à l'édition, puis enregistrée. Elle est échue quand le direct démarre. | Stocker une durée. Départ à pleine durée au démarrage du direct et à chaque passage de la scène à l'antenne. Hors antenne : durée figée. Confié à l'agent du dépôt le 2026-12-06, avec un test qui reproduit le défaut. |
| Les cadres vidéo ne se redimensionnent pas | `.vues` est une grille figée à deux colonnes égales ; la largeur de chaque cadre est bornée par `calc((100dvh - 380px) * 16 / 9)` (`main.css`). | Séparateur déplaçable entre Plan et Résultat, mémorisé, double-clic pour revenir à parts égales (lot R1). |
| ON AIR n'est pas à la place demandée | `#on-air` est une ligne à part entre les boutons de scène et les cadres (`index.html`), détachée de la vidéo. | ON AIR devient le voyant du cadre Résultat, collé à son bord supérieur (lot R1). Place confirmée par l'utilisateur. |

## 2. Audit du design actuel

Le ressenti « générique » a des causes précises, toutes mesurables dans `main.css` et `index.html` :

1. **La page n'est pas pensée pour une régie.** Colonne centrée de 1560 px au plus : sur un écran de 2576 px, plus de la moitié de la fenêtre est vide, et la vidéo, sujet de l'application, mesure environ 380 x 212 px.
2. **Une seule forme pour tout.** Scènes, Paramètres, Statistiques, iPad, Ajouter, champ de saisie : tout est une pilule de 44 px. La forme ne dit plus rien de la fonction ni de la hiérarchie.
3. **La palette et la typographie sont les réglages par défaut du moment.** Noir teinté (#121212), accent crème (#e4dccb), titre en serif (Fraunces) sur texte en Inter, petites rubriques en capitales espacées. Deux familles de caractères, contre « une famille par app » du cahier des charges design.
4. **L'information utile en direct est cachée.** Débit, images perdues, spectateurs et durée sont derrière un bouton « Statistiques » replié. Trois boutons repliés identiques s'empilent à droite sans contenu visible.
5. **Plan et Résultat se concurrencent.** Deux cadres identiques, chacun entouré d'une large marge grise (44 px de poignées), sans que l'un domine.
6. **Les scènes sont des mots.** Cinq pilules de texte, alors qu'une scène est une image.
7. **Le mixeur est un formulaire.** Curseurs horizontaux empilés avec un bouton « Muet » en texte, loin du vocabulaire d'une console.

Ce qui est sain et se garde : le bouton conforme au cahier des charges (géométrie, états, cibles de 44 px en tactile), le glisser et le redimensionnement des éléments du Plan (souris, tactile, stylet, aimantation), les menus avec encoche, la CSP stricte, les tests Playwright.

## 3. Proposition : une régie

### 3.1 Idée

StreamLight est une régie de diffusion. L'écran s'organise comme tel : le moniteur de programme domine, son voyant ON AIR est posé dessus comme sur un moniteur de plateau, les scènes sont une bande de vignettes, le son est une console. Références : matériel de diffusion japonais (moniteurs de contrôle, tranches de console), rigueur de grille suisse. Le seul geste fort est le moniteur et son voyant ; tout le reste se tait.

### 3.2 Principes

- Pleine fenêtre, aucune colonne centrée. L'espace gagné va à la vidéo.
- Une couleur ne sert qu'à une chose : le rouge signifie « à l'antenne », nulle part ailleurs. Le bleu clair signifie « sélectionné dans le Plan ».
- La pilule est réservée aux commandes (cahier des charges, chapitre 2). Les vignettes, cadres et champs ont des angles presque vifs.
- Rien d'utile en direct n'est replié : état du flux sous le moniteur, durée du direct dans la barre du haut.
- Une famille de caractères, dont la largeur porte la hiérarchie.
- Les zones se séparent par des filets, pas par des cartes ni des ombres.

### 3.3 Jetons

| Rôle | Valeur |
|---|---|
| Châssis | #25272a (gris régie neutre : le noir de la vidéo reste lisible comme noir) |
| Relief (commandes) | #303338 |
| Filet | #3a3d42 |
| Texte, texte secondaire | #eceef0, #a9aeb5 |
| À l'antenne | #ff4433 |
| Sélection, focus | #8fbcff |
| Niveaux | #5bd08a, #f0b541, #ff4433 |

Thème sombre seulement (décision de l'utilisateur).

Caractères : **Archivo** (licence SIL OFL, variable en graisse 100 à 900 et en largeur 62 à 125, chiffres tabulaires vérifiés dans le fichier). Large et gras pour ON AIR, légèrement élargi pour la durée et le compte à rebours, normal pour le reste. Fraunces et Inter sortent de l'interface (Fraunces reste dans les décors des thèmes). À embarquer par `@fontsource-variable/archivo`.

### 3.4 Disposition (PC)

```
+----------------------------------------------------------------+-----------+
| StreamLight   Twitch, chaîne v        00:12:34  Paramètres v  [Direct]     |
+----------------------------+-+---------------------------------+-----------+
| Plan              Ajouter v| | Résultat              Détacher  | Mixeur    |
| +------------------------+ | | [========= ON AIR ===========]  |  |  |     |
| | schéma des éléments    | |║| +----------------------------+  | Micro Jeu |
| +------------------------+ | | | vidéo native               |  +-----------+
| Calques                    | | +----------------------------+  | Tchat     |
|  oeil  Titre       Texte   | | Débit  Images/s  Perdues  ...   |           |
|  oeil  Compte à…   5 min   | |                                 |           |
+----------------------------+-+---------------------------------+           |
| [Démarrage] [Jeu] [Jeu + Webcam] [Webcam] [Pause] [Fin] [+]    |           |
+----------------------------------------------------------------+-----------+
```

- **Séparateur** (║) entre Plan et Résultat : glisser à la souris, au doigt ou au stylet, flèches au clavier, double-clic pour parts égales, position mémorisée. Le rectangle de la vidéo native suit (mécanisme existant `set_result_frame`).
- **ON AIR** : bandeau collé au-dessus de la vidéo, de la même largeur. Gris hors antenne, rouge plein en direct. Il est hors du rectangle vidéo, donc compatible avec la fenêtre native (rien ne peut se dessiner par-dessus elle).
- **État du flux** sous la vidéo, toujours visible : débit, images par seconde, images perdues, spectateurs, processeur, carte graphique.
- **Scènes** : vignettes 16:9 (affiche du thème ou schéma de la scène), cadre rouge sur la scène à l'antenne en direct, bouton d'ajout.
- **Calques** sous le Plan : un rang par élément, oeil pour afficher ou masquer, clic pour sélectionner, réglage de l'élément sélectionné au même endroit.
- **Mixeur** : une tranche par source, niveau vertical, curseur vertical, bouton de coupure qui dit son état (« Micro » ou « Micro coupé »).
- **Paramètres** : un seul menu (caméra, micro, sortie, iPad, raccourcis). Statistiques et iPad ne sont plus des boutons séparés.

### 3.5 iPad et iPhone

Même ordre de lecture, mêmes commandes aux mêmes places relatives. Fenêtre étroite : Résultat et son voyant en haut, bande de scènes défilante dessous, puis Mixeur, puis Plan et Calques. Cibles de 44 px, curseurs utilisables au doigt et au stylet. À maquetter après validation de la version PC.

### 3.6 Évolution demandée (artboard « Régie, évolution »)

Retour de l'utilisateur sur la première maquette : direction bonne, mais vumètres à soigner et ensemble « un peu sec ». Décision finale : tout de la version « évolution », sauf le moniteur.

- **Vumètres** : deux barres par source (gauche, droite), segments lumineux, repère de crête tenu 0,9 s, montée immédiate et descente lente, graduation en dB, valeur de crête chiffrée, lueur qui suit le niveau.
- **Moniteur** : celui de la première maquette, sur décision de l'utilisateur. Bandeau ON AIR plat collé au-dessus de la vidéo, image à angles vifs, sans cadre, sans halo ni lumière qui déborde. Aucune lecture de l'image n'est donc nécessaire.
- **Accent de marque** : violet du thème Nocturne (#a98bff) pour la sélection, le focus et le bouton « Démarrer le direct ». Le rouge reste réservé à l'antenne.
- **Console** : panneau en creux, curseurs à capuchon, graduations.
- **État du flux** : pastille « Flux stable », chiffres plus grands, courbe du débit.
- **Scènes** : vignettes plus grandes, numéro de raccourci, point rouge et lueur sur la scène à l'antenne.

## 4. Fonctions manquantes

Constat fait dans le code : quatre types d'éléments (écran, webcam, texte, compte à rebours), jeu de scènes fixe, aucune commande d'enregistrement, de transition ni de raccourci, débit fixe, statistiques processeur, carte graphique et images par seconde non renseignées, tchat sur iPad seulement.

| Priorité | Fonction | Pourquoi |
|---|---|---|
| A. Sérénité | Reconnexion automatique et alerte de direct tombé | Aujourd'hui un direct mort n'est pas détecté |
| A | Alerte de capture noire, statistiques réelles | L'état affiché doit être vrai |
| A | Enregistrement local, en même temps que le direct ou seul | Fonction de base d'OBS |
| A | Capture de jeu ou de fenêtre, choix de l'écran | Plein écran exclusif, second écran |
| B. Confort | Gérer les scènes : ajouter, renommer, réordonner, dupliquer, supprimer | Jeu de scènes figé aujourd'hui |
| B | Calques : masquer, ordre, verrou ; annuler et rétablir | Édition sans crainte |
| B | Image et logo comme éléments, rognage et coins arrondis de la webcam | Habillage minimal |
| B | Titre et catégorie du direct modifiables (API Twitch, droits à vérifier) | Évite d'ouvrir le site Twitch |
| B | Tchat dans la fenêtre PC, avec envoi | Un seul écran suffit |
| B | Réglages de sortie : débit, définition, images par seconde | Connexions modestes |
| B | Transition en fondu entre scènes (module présent dans le moteur) | Coupe franche aujourd'hui |
| C. Ambition | Micro : suppression de bruit, porte, compresseur (modules présents, NVIDIA à vérifier) | Son propre sans logiciel tiers |
| C | Son par application : jeu, Discord, musique sur des tranches séparées (à vérifier dans le moteur embarqué) | Le « Jeu » capte tout le bureau aujourd'hui |
| C | Raccourcis Stream Deck (plan existant), raccourcis clavier globaux | Mains sur le jeu |
| C | Pilotage depuis l'iPad : scènes, micro, direct | iPad comme télécommande |
| C | Tampon de rediffusion et marqueurs Twitch | Garder les bons moments |
| Plus tard | Alertes (abonnements, dons), module de scènes par IA | Étape 2 du projet |

## 5. Approches

| | Principe | Pour | Contre |
|---|---|---|---|
| A. Reprise « Régie » | Nouvelle structure d'écran, nouveaux jetons, puis fonctions par lots | Règle les trois défauts et le fond du problème, accueille les fonctions manquantes sans rustine | Réécrit `index.html` et `main.css`, tests Playwright de position à refaire |
| B. Retouches | Garder la page, déplacer ON AIR, ajouter un séparateur, changer couleurs et caractères | Rapide | La colonne centrée, les pilules partout et les panneaux repliés restent : le ressenti ne change pas |
| C. Deux modes | Un mode Préparation (Plan en grand) et un mode Direct (Résultat en grand) | Chaque moment a son écran | Les commandes changent de place d'un mode à l'autre, contraire à la règle « même commande, même place » |

Recommandation : A. Le séparateur donne le bénéfice de C sans changer de mode.

## 6. Lots et critères de réussite

| Lot | Contenu | Réussi quand |
|---|---|---|
| R1. Structure et habillage | Pleine fenêtre, séparateur mémorisé, ON AIR sur le Résultat, durée et état du flux visibles, Archivo, jetons, menu Paramètres unique, scènes en vignettes (affichage, touches 1 à 9), liste des calques (sélection), tranches et vumètres. Interface seule, aucune commande nouvelle. Plan : `docs/superpowers/plans/2026-12-06-regie-r1-structure.md` | Sous Windows : la vidéo suit le séparateur sans décalage à 100, 125 et 150 % ; mesures du cahier des charges tenues ; à 2560 px la vidéo dépasse 1100 px de large |
| R2. Scènes et calques | Gestion des scènes (ajouter, renommer, réordonner, dupliquer, supprimer), calques (masquer, ordre, verrou), annuler et rétablir | Ajouter, renommer, réordonner au glisser (vignette soulevée, voisines qui s'écartent), masquer un calque, tout enregistré |
| R3. Console | Niveaux par canal (gauche, droite) venus du moteur, filtres micro, son par application si le moteur le permet | Niveaux justes, suppression de bruit audible sur un enregistrement d'essai |
| R4. Sérénité | Reconnexion, alertes, statistiques réelles, enregistrement local | Câble réseau débranché 20 s : le direct reprend seul ou l'alerte s'affiche ; fichier lisible |
| R5. Twitch | Tchat PC, titre et catégorie | Message envoyé visible sur Twitch, titre modifié visible |
| R6. Habillage | Fondu, image et logo, webcam arrondie, raccourcis Stream Deck, pilotage iPad | Selon plans dédiés |

Chaque lot : tests automatiques sous Linux, puis `bundle` et porte humaine sous Windows. Le lot des scènes animées en cours (Fond, thèmes, Pause) se termine avant R1 ; son menu Thème sera repris dans les Calques.

## 7. Décisions à prendre

1. Approche A et maquette « évolution » avec le moniteur de la première version (décidé).
2. ON AIR collé au-dessus de la vidéo Résultat (décidé).
3. Ordre des lots : R1, R4, R2, R3, R5, R6 (décidé).
4. Thème : sombre seulement (décidé).
