# Glisser une scène vers le Stream Deck Neo : conception (étape 1)

Validée par l'utilisateur le 2026-12-07 (« ok » au plan en deux étapes, étape 1 d'abord). Elle précise et remplace, pour les scènes, la section 6 de `2026-12-06-scenes-animees-design.md`.

## Intention

Tirer une scène de StreamLight et la déposer sur une touche du Stream Deck Neo, dans DriverSD-Neo Custom : la touche est créée toute seule, avec le nom et l'image de la scène, et un appui met cette scène à l'antenne. Le driver n'est pas modifié.

## Ce que fait déjà le driver (constaté dans son dépôt)

- Un fichier déposé depuis l'Explorateur sur une touche crée une touche « Ouvrir » : titre = nom du fichier sans extension, icône = icône du fichier (`IShellItemImageFactory`), appui = ouverture du fichier. `.exe`, `.lnk` et `.url` sont prévus.
- Il n'accepte que les glissers de type fichier : un glisser HTML venu d'une page web n'arrive pas jusqu'à lui.
- La cible enregistrée dans la touche est le chemin du fichier déposé.

## Buts, hors périmètre

- But : un geste, aucun réglage. Ni port réseau, ni mot de passe.
- But : renommer une scène ne casse pas une touche déjà posée.
- Hors périmètre (étape 2, à décider après essai) : touche allumée quand la scène est à l'antenne, compatibilité obs-websocket, retouche du driver.
- Hors périmètre : carrés Démarrer, Arrêter, Couper le micro. Le mécanisme doit pouvoir les accueillir plus tard, sans les réaliser ici.
- À éviter : toute action autre que « afficher une scène » par ce canal dans ce lot (voir Contraintes).

## Approches

1. **Retenue** : un fichier raccourci par scène, glissé hors de la fenêtre par un glisser natif Windows ; l'appui ouvre le raccourci, qui transmet l'action à StreamLight déjà ouvert. Aucun changement du driver.
2. Écartée pour cette étape : StreamLight parle obs-websocket et le driver le pilote comme OBS. Meilleur résultat (effet immédiat, touche allumée) mais serveur à écrire et retouche du driver : c'est l'étape 2.
3. Écartée : glisser HTML depuis la page. Le driver ne le reçoit pas.

## Comportement

### Identifiant de scène

Chaque scène reçoit un identifiant stable (court, généré une fois, enregistré dans `scenes.json`). Les fichiers existants sont complétés à la lecture, sans changer la version du format si la lecture reste compatible, sinon avec une migration testée.

### Raccourcis

- Dossier `%APPDATA%\obs-leger\raccourcis\`, tenu à jour par l'appli au démarrage et à chaque changement de scènes.
- Par scène : un raccourci nommé comme la scène (c'est ce nom que le driver reprend en titre) et une icône carrée tirée de sa vignette (256 px, fond opaque ; à défaut de vignette, un pictogramme).
- Forme retenue : fichier `.url` (texte) pointant vers `streamlight://scene/<identifiant>`, avec son icône (`IconFile`). Elle s'écrit sans COM ni `unsafe`, et c'est la forme des raccourcis de jeux que le driver ouvre déjà. Elle demande d'enregistrer le schéma `streamlight` pour l'utilisateur : module officiel de liens profonds de Tauri, à vérifier dans sa documentation. Repli si blocage constaté : `.lnk` vers l'exécutable avec `--action scene:<identifiant>`, à signaler dans le rapport.
- Renommage : un nouveau raccourci au nouveau nom est écrit, l'ancien est conservé (il pointe vers le même identifiant), pour que la touche déjà posée continue de marcher. Suppression d'une scène : tous ses raccourcis et son icône sont retirés.
- Noms de fichiers assainis pour Windows (caractères interdits, noms réservés, longueur), deux scènes de même nom distinguées.

### Le geste

- Sur une vignette de scène de la bande : presser puis tirer hors de la bande (seuil de quelques pixels au-delà de son bord) lance le glisser natif du raccourci de cette scène, avec son icône pour image de glisser. Un clic sans déplacement reste « afficher la scène ». Un déplacement qui reste dans la bande ne fait rien dans ce lot (réservé au réordonnancement futur).
- Glisser natif : `tauri-plugin-drag` (CrabNebula, `startDrag` avec une liste de fichiers), API, version et permission à vérifier dans sa documentation.
- Repli sans condition et accès clavier : une ligne « Ouvrir le dossier des raccourcis » dans le menu Paramètres, à place fixe. On glisse alors depuis l'Explorateur, avec le même résultat.

### L'appui sur la touche

- Le driver ouvre le raccourci, Windows lance l'exécutable avec l'adresse.
- StreamLight n'a qu'une instance (module officiel d'instance unique, à vérifier, avec sa prise en charge des liens profonds) : le second lancement transmet l'adresse à l'instance ouverte et se termine aussitôt, sans ouvrir de fenêtre.
- L'instance ouverte affiche la scène par la même commande que le clic sur la vignette. Scène inconnue : rien, une ligne de journal.
- StreamLight fermé : il s'ouvre normalement, puis affiche la scène.
- Objectif : moins de 200 ms entre l'appui et le changement de scène. À mesurer sous Windows et à donner dans le rapport ; au-delà, c'est un argument pour l'étape 2.

## Contraintes

- Le schéma `streamlight://` est joignable par n'importe quel programme ou page web. Dans ce lot il n'accepte que `scene/<identifiant>` avec un identifiant connu ; tout le reste est ignoré et journalisé. Démarrer ou arrêter un direct par ce canal demandera une décision séparée.
- `unsafe` uniquement dans `crates/engine/src/preview_gpu.rs`.
- Dépendances nouvelles limitées au glisser natif, à l'instance unique et aux liens profonds, API et versions vérifiées dans leur documentation.
- L'installateur et la mise à jour automatique ne doivent pas être perturbés par l'instance unique (relance après installation).
- Rien n'est écrit hors de `%APPDATA%\obs-leger\raccourcis\`, hormis l'enregistrement du schéma pour l'utilisateur courant.

## Tests d'abord

Rust, sous Linux, logique pure :

- identifiants : générés, stables, complétés sur un `scenes.json` existant ;
- lecture de l'adresse : `streamlight://scene/<id>` accepté, tout le reste refusé (autre action, identifiant inconnu, caractères hostiles, adresse trop longue) ;
- contenu du `.url` et conteneur de l'icône ;
- synchronisation du dossier : ajout, renommage (ancien raccourci conservé), suppression (tout retiré), noms assainis, homonymes.

Interface, Playwright (bureau et iPad), API simulée :

- tirer une vignette hors de la bande appelle le glisser natif avec le fichier de cette scène ; un clic affiche la scène ; un glisser qui reste dans la bande ne déclenche rien ;
- la ligne « Ouvrir le dossier des raccourcis » existe, à place fixe ;
- l'arrivée d'une adresse de scène change la scène affichée.

## Vérification humaine (nouvelle porte)

Sous Windows, driver ouvert : tirer une scène sur une touche du Neo crée la touche avec son nom et son image ; l'appui change la scène, délai ressenti noté ; après renommage de la scène, la touche marche encore ; StreamLight fermé, l'appui l'ouvre sur la scène ; un second lancement de StreamLight ne crée pas de seconde fenêtre.

## Laissé à l'implémentation

Forme de l'identifiant, façon de produire l'icône à partir de la vignette (dessin côté interface envoyé au moteur, ou dessin côté Rust), seuil exact du geste, noms des commandes ajoutées au contrat, critères et porte humaine à la suite des existants.
