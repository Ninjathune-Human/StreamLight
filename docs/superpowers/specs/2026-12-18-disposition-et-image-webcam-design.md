# Disposition de l'écran principal, minuteur dans le bandeau, balance des blancs et teinte

Date : 2026-12-18. Demandé par l'utilisateur sur une capture annotée de la v0.1.128. Il a choisi la teinte vert / magenta et autorise l'adaptation des seuls tests existants qui vérifient l'ancienne disposition ou l'ancien filtre de couleur.

## 1. Bande des scènes sous le Résultat

La bande des vignettes de scènes (Début de stream, En jeu, Jeu + Webcam, Webcam, Pause, Fin de Stream) quitte le bas de la fenêtre. Elle se place dans la colonne de droite, juste sous la vue Résultat et sa ligne d'état (Hors antenne, débit, images perdues, spectateurs), sur la largeur de cette colonne.

La hauteur libérée en bas de la colonne de gauche revient aux réglages de la scène (calques et boutons d'ajout).

Les vignettes gardent leur taille, leur ordre, leurs pastilles et leurs interactions. Si la place manque, la bande défile horizontalement, sans réduire les vignettes.

## 2. Séparateur entre Plan et réglages de la scène

Un séparateur horizontal, qu'on peut glisser, s'ajoute dans la colonne de gauche, entre la vue Plan et la zone des réglages de la scène.

- Il change la part de hauteur entre les deux zones, avec des minimums raisonnables pour chacune.
- Il suit le séparateur vertical qui existe déjà entre Plan et Résultat : même apparence (poignée discrète) et même comportement à la souris, au doigt et au stylet. Le doigt dispose d'une zone de saisie d'au moins 44 px.
- Un double clic ou un double tap le remet à sa position par défaut.
- La proportion est enregistrée et retrouvée au lancement, comme pour l'autre séparateur.
- La vue Plan garde le rapport d'image du canevas : elle se redimensionne dans la hauteur qu'on lui donne.

## 3. Minuteur dans le bandeau ON AIR

Le minuteur de durée du direct (00:00:00) quitte la barre du haut. Il se place dans le bandeau au-dessus du Résultat, juste après « ON AIR », sur la même ligne.

Le bandeau est agrandi : il gagne en hauteur, « ON AIR » et le minuteur sont plus grands, avec des chiffres tabulaires pour le minuteur.

Le minuteur garde exactement son comportement : il démarre et s'arrête avec le direct, et garde ses états et couleurs actuels. Il n'existe plus qu'à un seul endroit. Rien ne le remplace dans la barre du haut : les commandes qui restent y gardent leur ordre.

## 4. Espace entre Audio et Vidéo

Dans le panneau de droite, un espacement net sépare la section Audio de la section Vidéo. Prendre le même écart que celui qui sépare d'autres groupes de l'interface, avec les jetons d'espacement existants.

## 5. Balance des blancs (correction) et teinte (nouveau réglage)

**Cause du défaut.** `crates/engine/src/obs.rs`, dans `apply_webcam_image`, crée le filtre par `ObsFilterRef::new("color_filter", ...)`. Dans libobs 32.1.0 (`plugins/obs-filters/color-correction-filter.c`), deux filtres sont enregistrés :

- `color_filter` (version 1, obsolète), qui lit la clé `color` ;
- la version 2, d'identifiant versionné `color_filter_v2`, qui lit `color_multiply` et `color_add`.

L'identifiant non versionné donne la version 1, qui ignore `color_multiply`. La balance des blancs est donc sans effet, alors que luminosité et contraste agissent.

**Correction.** Créer le filtre version 2. Vérifier dans le code de libobs 32.1.0, et non de mémoire, l'identifiant exact que libobs donne à une source enregistrée avec `.version = 2` (attendu : `color_filter_v2`), ainsi que les bornes des réglages de la version 2. Confirmer par un test l'identifiant utilisé.

**Teinte.** Nouveau curseur « Teinte », de -100 à 100, placé sous « Balance des blancs », avec le même composant et le même comportement que les trois autres (valeur affichée, enregistrement, Réinitialiser).

- La teinte corrige l'axe vert / magenta, comme la Teinte des outils de retouche photo. La balance des blancs garde l'axe froid / chaud.
- Valeur négative : plus de vert, rouge et bleu atténués. Valeur positive : plus de magenta, vert atténué. Les deux corrections se combinent dans `color_multiply`.
- Le gain du canal le plus atténué à ±100 suit la même logique et le même ordre de grandeur que la balance des blancs (`WARMTH_STRONG`). C'est au constructeur de le régler, en documentant la valeur.
- Zéro partout : image strictement inchangée, et aucun filtre posé.

Modèle : `crates/core/src/webcam_image.rs` (ajout de la teinte, valeur par défaut 0). L'ancien fichier de réglages reste lisible.

## Contraintes

- Règles de design de l'utilisateur :
  - une même commande garde sa place dans tous les modes ;
  - une fonction ne se déclenche que d'une seule façon ;
  - tout fonctionne à la souris, au tactile et au stylet ;
  - le design reste sobre ;
  - les jetons CSS existants sont utilisés (le test « fondations-statique » les vérifie).
- Aucune nouvelle dépendance, police ni image.
- `unsafe` reste interdit hors des deux fichiers déjà autorisés.
- Tests :
  - l'utilisateur autorise l'adaptation des seuls tests existants qui vérifient l'ancienne disposition (bande des scènes en bas, minuteur dans la barre du haut, absence de séparateur entre Plan et réglages, espacement du panneau de droite) ou l'ancien filtre de couleur (identifiant, JSON des réglages d'image) ;
  - tout autre test existant reste intouché ; si un autre test casse, corriger le code.

## Vérification

- **Tests Rust :**
  - identifiant du filtre (version 2) ;
  - JSON avec la teinte ;
  - neutre à zéro ;
  - combinaison de la balance des blancs et de la teinte ;
  - lecture d'anciens réglages.
- **Playwright, sur PC et iPad :**
  - la bande des scènes est sous le Résultat ;
  - le séparateur change les hauteurs, est enregistré, et se remet par double clic ;
  - le minuteur est dans le bandeau, après ON AIR, et n'est plus dans la barre du haut ;
  - l'espace entre Audio et Vidéo est là ;
  - le curseur Teinte fonctionne.
- **Capture de contrôle :** `/tmp/envoi/Disposition apres.png`, la fenêtre principale à 2560 x 1080, proche de l'écran 21:9 de l'utilisateur.
- CI complète verte, release publiée.
- **À tester sous Windows :**
  - balance des blancs et teinte visibles sur la webcam ;
  - séparateur ;
  - minuteur pendant un direct.
