# Réglages d'image de la webcam : conception courte

Date : 2026-12-07. Demande de l'utilisateur : « rajoute des fonctions pour régler l'image de la webcam : luminosité, contraste, balance des blancs ».

## Intention

Corriger l'image de la webcam depuis StreamLight, sans ouvrir un autre logiciel : trois curseurs, effet visible aussitôt dans le Résultat.

## Buts, hors périmètre

- But : Luminosité, Contraste, Balance des blancs (du froid au chaud), et un retour aux valeurs neutres.
- But : le réglage vaut pour la caméra, donc pour toutes les scènes où elle apparaît. On ne règle pas deux fois la même caméra.
- Hors périmètre : saturation, netteté, exposition et autres réglages du pilote de la caméra, profils multiples, réglage par scène.

## Approches

1. **Retenue : filtre de correction des couleurs de libobs** (module `obs-filters`, présent dans l'installation) posé sur la source webcam. L'enveloppe `libobs-wrapper` 10.0.2 expose des filtres (`sources::ObsFilterRef`, `scenes::ObsSceneExtFilter`) : identifiant du filtre, noms et plages de ses réglages à vérifier dans la documentation et le code de libobs, sans rien deviner. La balance des blancs passe par le gain par couleur du filtre, calculé à partir d'un seul curseur froid / chaud.
2. Écartée : réglages matériels de la caméra par DirectShow. Ils dépendent de chaque caméra et demandent des appels COM, donc du `unsafe` hors du module autorisé.

## Comportement

- Calque Webcam sélectionné : dans la rangée d'outils, un bouton « Image » avec encoche, à côté de « Miroir », à place fixe. Il ouvre un panneau de trois curseurs : Luminosité, Contraste, Balance des blancs, chacun avec sa valeur, et « Réinitialiser ».
- Curseurs utilisables à la souris, au clavier (flèches), au doigt et au stylet ; cibles de 44 px. Double-clic ou double toucher sur un curseur : retour au neutre de ce curseur.
- L'effet s'applique pendant le déplacement (envois limités en cadence), dans le Résultat et sur le direct.
- Valeurs enregistrées dans la configuration, par caméra (identifiant du périphérique), réappliquées au démarrage et quand la caméra change. Valeurs neutres : aucun filtre posé, image strictement inchangée.
- Caméra absente : les curseurs restent réglables, appliqués quand elle revient.
- Le miroir existant n'est pas modifié.

## Tests d'abord

Rust, sous Linux :

- conversion pure des trois curseurs vers les réglages du filtre, dont la balance des blancs (neutre = gains égaux, chaud = plus de rouge et moins de bleu, froid l'inverse, bornes) ;
- enregistrement et relecture par caméra, valeurs hors bornes ramenées dans les bornes, fichier de configuration ancien lu sans erreur ;
- moteur simulé : filtre posé à la première valeur non neutre, mis à jour ensuite, retiré au retour au neutre, réappliqué après changement de caméra.

Interface, Playwright (bureau et iPad) : bouton « Image » visible seulement pour un calque Webcam, à place fixe ; trois curseurs et leur valeur ; clavier ; réinitialisation ; aucun débordement à la largeur minimale du volet.

## Vérification humaine

Sous Windows, webcam branchée : chaque curseur agit sur l'image du Résultat ; au neutre l'image est identique à l'image sans réglage ; les valeurs sont retrouvées après redémarrage ; le réglage vaut dans les scènes « Webcam » et « Jeu + Webcam » ; aucune image perdue en plus.

## Laissé à l'implémentation

Plages et pas des curseurs, formule de la balance des blancs, nom des commandes ajoutées au contrat, critères et porte humaine à la suite des existants.
