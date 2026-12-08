# Fiche de scène (lot 6), tranche 1

Spec : docs/superpowers/specs/2026-12-08-fiche-scene-design.md. Le lot est coupé en deux ; cette tranche est complète et cohérente, la suivante est annoncée dans DECISIONS.

Tranche 1 : gestion des scènes et des calques.
1. Rust : champ facultatif `visible` d'un calque (relu sans migration, omis quand vrai, calque masqué non mis à l'antenne), commande `delete_scene` (dernière scène refusée, voisine affichée d'abord, raccourci retiré), renommer et dupliquer par `save_scene` (identifiant gardé, nouvel identifiant).
2. Interface : en-tête de la fiche (touche, nom, crayon, menu Dupliquer et Supprimer avec confirmation armée), interrupteur afficher / masquer sur chaque calque, Écran et Webcam dans Ajouter.

Tranche 2 (non faite) : lignes dépliables sur place avec chevron et pastilles, disparition de la rangée d'outils, réordonnancement par glisser et au clavier.
