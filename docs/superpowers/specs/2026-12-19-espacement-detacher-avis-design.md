# Écarts entre sections, retrait de « Détacher », messages d'alerte en bas du volet

Date : 19 décembre 2026. Demandes de l'utilisateur sur la v0.1.136, ajoutées au lot « les titres de section défilent avec leurs rangs » (`2026-12-19-titres-qui-defilent-design.md`).

- « Supprimer la barre et rajouter un peu d'espace entre chaque section. »
- « Supprimer le "Détacher", il ne sert plus à rien. »
- « Les messages d'alerte, affiche-les en bas de la zone, après Audio et Vidéo, tout en bas, pour éviter les redimensionnements d'écran. »

## 1. Sections des réglages de scène

- Le filet horizontal entre le bouton « Ajouter un calque » et la section « Scène » est supprimé.
- **Écart unique de 24 px avant chaque titre de section** (« Toutes les scènes », « Calques », « Scène »). Il remplace les 16 px actuels entre sections et vaut aussi entre l'en-tête de la scène (touche, nom, crayon, « … ») et le premier titre. L'écart entre un titre et sa liste reste de 4 px.
- Rien d'autre ne change dans les sections.

## 2. Retrait de « Détacher »

- Le bouton `#resultat-detacher` de l'en-tête du Résultat est retiré, ainsi que le code d'interface qui ne sert qu'à lui : libellé Détacher / Rattacher, gel d'état et message « affiché dans la fenêtre détachée ». Le titre « Résultat » reste seul dans l'en-tête, à sa place.
- Le Résultat est toujours affiché dans la fenêtre principale. Si un état « détaché » enregistré peut rouvrir la fenêtre séparée au démarrage, l'interface la rattache avec les commandes existantes. Sans commande existante pour le faire, le signaler dans le rapport au lieu de toucher au Rust.
- **Rust inchangé** : `commands.rs` garde ses 60 commandes, même si la commande d'ouverture de la fenêtre séparée n'a plus d'appelant. Le rapport le mentionne, ainsi que tout raccourci Stream Deck ou toute adresse `streamlight://` qui y mènerait encore.

## 3. Messages d'alerte en bas du volet Audio et Vidéo

Constat : le bandeau `#avis` s'affiche en haut de la fenêtre, sur toute la largeur. Il pousse toute la mise en page vers le bas quand il apparaît ou disparaît, et ses longs messages tiennent sur une seule ligne très longue.

- Le bandeau s'affiche tout en bas du volet Audio et Vidéo, sous la section Vidéo, dans l'espace libre du volet. Il ne change ni la taille ni la position de rien d'autre quand il apparaît ou disparaît.
- Le texte va à la ligne dans la largeur du volet.
- Le bouton « Masquer » reste sous le texte, en bouton discret de 28 px, et son texte s'aligne sur celui du message.
- Forme : bloc de rayon 10 (rang), puisque le texte tient sur plusieurs lignes. Le triangle d'avertissement en `--warn` et le reste de son apparence sont inchangés.
- Si un message dépasse la hauteur libre, le bandeau défile à l'intérieur au lieu de pousser le volet.
- Dans les dispositions sans volet latéral (iPad en portrait, si c'est le cas), le bandeau se place tout en bas de la colonne qui contient Audio et Vidéo, avec la même règle : il ne déplace rien.

## Tests

Autorisation de l'utilisateur : adapter les tests existants qui visent le bouton « Détacher », le filet et les écarts entre les sections, et la position du bandeau d'alerte. Aucun autre test existant ne change.

Nouveaux tests, écrits avant le code :

1. Aucun filet entre « Ajouter un calque » et le titre « Scène ». Écart de 24 px (à 1 px près) avant chacun des trois titres de section, mesuré depuis le bas de l'élément précédent.
2. Aucun bouton « Détacher » ni « Rattacher » dans la fenêtre principale ; l'en-tête du Résultat ne contient que son titre.
3. Avec un message d'alerte visible, le bandeau se trouve dans le volet Audio et Vidéo, sous la section Vidéo, et son bas touche le bas du volet, au retrait près. Les rectangles du Plan, du Résultat, des réglages de scène et des cartes de scène sont identiques avant et après l'apparition du bandeau. Un message long va à la ligne sans élargir le volet.
