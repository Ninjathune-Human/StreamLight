# Aperçu natif intégré à la fenêtre : conception courte

Statut : approuvé par l'utilisateur le 2026-12-06 (« oui je valide tout »).

## Intention

L'utilisateur : « l'écran principal sert à mettre en place les assets, la vidéo native montre le résultat. J'aimerais que la vidéo native soit dans l'application et pas à côté dans une autre fenêtre. » Il ne veut plus de l'aperçu image en mauvaise qualité dans la fenêtre.

## Décision

1. La vidéo native (rendu direct de libobs) devient un cadre « Résultat » placé dans la fenêtre principale. Un bouton « Détacher » la sort dans une fenêtre séparée (second écran), le même bouton la rattache. Une seule fonction, deux états, même emplacement du bouton.
2. L'aperçu image intégré (copie du GPU vers le processeur, JPEG, base64) est supprimé : commande `get_preview`, rendu JPEG, bouton « Aperçu » du menu Paramètres, logique d'échec et de nouvel essai, tests associés. Le plan de placement reste un schéma d'éléments étiquetés. Cela retire aussi une part du code `unsafe` de `preview_gpu.rs` (lecture de texture), sans en ajouter ailleurs.
3. Disposition : plan et résultat côte à côte quand la fenêtre est large, empilés sinon. Les deux gardent le rapport 16:9.

## Fonctionnement technique (à vérifier dans le code, pas à deviner)

- Constat de la lecture de wry 0.58.2 : la page web est un contrôleur WebView2 hébergé dans une fenêtre enfant (`WS_CHILD`), placée au premier plan à sa création seulement ; les redimensionnements utilisent `SWP_NOZORDER`. Une fenêtre enfant sœur créée ensuite et placée en haut de la pile reste au-dessus.
- Le moteur crée déjà l'affichage libobs comme fenêtre enfant d'un HWND donné (`ObsDisplayCreationData` avec position et taille). Intégré : le HWND parent est celui de la fenêtre principale, le rectangle est celui du cadre « Résultat ».
- La page signale le rectangle du cadre en pixels physiques (observateur de taille et de défilement, facteur d'échelle de l'écran) ; une commande met à jour la position et la taille de l'affichage. Détaché : comportement actuel (fenêtre de premier niveau).
- Contrainte « espace aérien » : rien de la page ne peut se dessiner par-dessus le cadre (menus, infobulles, boîtes de dialogue). Le cadre est donc une zone réservée ; une boîte de dialogue de la page doit masquer ou réduire l'affichage tant qu'elle est ouverte.
- Repli si l'intégration pose problème : fenêtre séparée « liée » (propriétaire = fenêtre principale) qui reste devant elle, la suit et se réduit avec elle.
- Fermeture : retirer l'affichage (`remove_display`) avant de détruire le HWND, comme déjà documenté.

## Hors périmètre

iPad et iPhone n'ont pas ce cadre (la page de tchat ne change pas). Le menu Paramètres perd la ligne Aperçu au profit du bouton Détacher.

## Vérification

Seulement sous Windows, par un `bundle` : image fluide dans le cadre, bonne taille et bonne position à 100 %, 125 % et 150 % d'échelle, redimensionnement et défilement de la fenêtre, plein écran, deuxième écran à échelle différente, détacher puis rattacher plusieurs fois, aucune image figée en haut de la pile après un redimensionnement, fermeture sans plantage et sans couper un direct.
