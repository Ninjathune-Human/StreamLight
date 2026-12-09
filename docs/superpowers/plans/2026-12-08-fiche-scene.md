# Fiche de scène (lot 6), tranche 1

Spec : docs/superpowers/specs/2026-12-08-fiche-scene-design.md. Le lot est coupé en deux ; cette tranche est complète et cohérente, la suivante est annoncée dans DECISIONS.

Tranche 1 : gestion des scènes et des calques.
1. Rust : champ facultatif `visible` d'un calque (relu sans migration, omis quand vrai, calque masqué non mis à l'antenne), commande `delete_scene` (dernière scène refusée, voisine affichée d'abord, raccourci retiré), renommer et dupliquer par `save_scene` (identifiant gardé, nouvel identifiant).
2. Interface : en-tête de la fiche (touche, nom, crayon, menu Dupliquer et Supprimer avec confirmation armée), interrupteur afficher / masquer sur chaque calque, Écran et Webcam dans Ajouter.

Tranche 2, coupée en deux livraisons : 2a la fiche dépliable (ci-dessous), 2b le réordonnancement par glisser et au clavier.

Tranche 2a : la fiche dépliable (interface seule).
1. Réducteur : action `addBackground` (un seul Fond par scène, au plus bas de l'empilement).
2. Lignes : Tchat, Musique, Transition toujours en tête (icône, nom, pastille, interrupteur ou place vide), puis un rang par calque (icône du type, nom, chevron, pastille, interrupteur) ; une seule ligne dépliée, synchronisée avec la sélection du Plan ; les réglages de l'ancienne rangée d'outils (champ, Miroir, Image, Supprimer) sont déplacés dans la ligne dépliée, les pastilles (musique, transition, thème, durée) dans leur ligne.
3. Menus de pastille flottants (posés sous ou sur leur bouton, hors de la liste qui défile), barre d'ajout en bas de la liste, interrupteur Tchat dans sa ligne (le bouton du Résultat disparaît).
4. Tests : 12 nouveaux (« fiche dépliable »), un test unitaire du réducteur, 38 tests existants réécrits sans perte de couverture.


Tranche 2b : le réordonnancement (interface seule).
1. Tests d'abord : réducteur `moveItem` (unitaire), ordre reçu par le moteur (Rust), et Playwright « réordonner » (souris, doigt, stylet, clavier, Échap, bornes, mouvement réduit, captures).
2. Réducteur `moveItem` (Fond au plus bas, musique de côté, sélection suivie) ; poignée de six points sur chaque ligne d'empilement (place vide sur les autres) ; geste en Pointer Events avec capture sur la poignée.
3. Monter et Descendre dans la ligne dépliée ; l'ordre est enregistré une fois, à la dépose.

Retouche de la fiche (2026-12-09) : tests de mise en page mesurés d'abord (alignement des colonnes, hauteurs, pastilles, rangée d'actions, débordements, fondus), puis grille unique, pastilles, ligne dépliée au gabarit unique, Image repliable, menus bornés au volet, fondus de bord ; environ 30 tests existants réécrits sans perte de couverture.
