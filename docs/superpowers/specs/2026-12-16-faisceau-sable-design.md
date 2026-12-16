# Thème Faisceau, version « sable » : nouveau dessin validé, rendu par le shader existant

Date : 2026-12-16. Validé par l'utilisateur après cinq aperçus (début, pause, fin « A escalier », transition). Méthode choisie par l'utilisateur : shader en direct (pas de vidéo). Il remplace le dessin actuel du thème Faisceau (commit a242fe5), refusé par l'utilisateur.

## Référence qui fait foi

`tools/shaders/faisceau/reference/reference.html` : page canvas 2D, déterministe, qui contient exactement le dessin validé (fonction `scene(ecran, t, compte, frame)`, transition `transition(p)`, film `film(t, frame)`). `capturer.mjs` dans le même dossier en extrait des images (`node capturer.mjs <dossier> [t1,t2,…]`). Toutes les valeurs (couleurs, largeurs, écarts, chemins, temps, caméra, fond) se lisent dans ce fichier. Les textes dessinés par la page servent seulement à l'aperçu : dans StreamLight ce sont des calques, le shader ne dessine aucun texte.

Écrans de la référence → scènes StreamLight : `debut` → starting, `pause` → pause, `finA` → ending, transition → transition `faisceau`. `finB` est une piste écartée : ne pas la reprendre.

## Ce qui doit être reproduit

- Couleurs strictes des 4 bandes, dans l'ordre : `#00c8ff` (cyan, « bleu »), `#18ff4a`, `#ffe600`, `#ff1f3a` ; filet noir `#0d0703` entre les bandes et autour ; pas d'effet néon (ni halo, ni cœur clair) ; ombre portée douce sur le sable sous le ruban (pas de segments visibles).
- Chaque bande se dessine seule : vert, puis jaune, puis rouge (retard 0,32 s, durée 2,6 s, `easeInOut`) ; le cyan part 4,6 s après le début du cycle, plus lentement (durée x1,25), depuis l'autre extrémité (sens inverse). L'effacement suit le même principe (cyan 1,0 s après). Voir `visiblesA`.
- Caméra : au début du dessin, gros plan (x1,95) qui suit la tête du vert, puis recul jusqu'au cadrage large ; replongée sur la queue pendant l'effacement. Voir le bloc « caméra collée à la tête » de `scene`.
- Chemins :
  - début : deux courbes de Bézier ; le cyan se détache vers le haut à partir de 40 % du chemin (type `virage`, angle -0,75 rad entre 40 et 62 %) et sort par le haut de l'écran ;
  - pause : droite montante, cercle (centre 1300,430, rayon 290, 269 degrés), sortie vers le bas qui recoupe l'entrée ; le cyan reste collé aux autres ; au croisement, le second passage est dessiné par-dessus le premier (passages [0,62 ; 1]) ;
  - fin : escalier rétro (droites et quarts de cercle de rayon 220).
  Les Béziers peuvent être approchées par des arcs et des droites, ou les chemins précalculés côté Rust et transmis au shader : au choix du constructeur, tant que le rendu reste fidèle à la référence.
- Fond : ciel sombre de tempête de sable, soleil voilé, ruines et arche au loin, trois plans de dunes, brume en bandes adoucies, grains de sable portés par le vent derrière et devant le ruban, grain de pellicule et vignette appliqués au fond seulement (le ruban garde ses couleurs pleines). Boucles : début 20 s, pause 24 s, fin 16 s, sans raccord visible (le ruban est absent au point de bouclage).
- Transition (1200 ms, coupe à 570 ms) : quatre bandes géantes inclinées de -14 degrés, séparées de noir, frappent l'écran en accélérant ; le cyan arrive du côté opposé ; traînées de vitesse, gerbe de sable au bord d'attaque, couverture totale de l'image à la coupe, éclair bref (0,75·e^(-28·d)), nuage de poussière, secousse amortie, puis sortie des bandes dans leur direction. Hors des bandes, transparent.
- Résolution : la référence est écrite en repère 1920x1080 ; le shader suit le canevas.

## Compte à rebours (choix du coordinateur, à valider par l'utilisateur sous Windows)

Les entrées actuelles du moteur (`crates/core/src/shader.rs`, `ShaderInputs`) restent inchangées et leurs tests Rust aussi :
- `tighten` (0 à 1 dans les dix dernières secondes) pilote l'intensité : vent de sable deux fois plus dense et rapide, et caméra qui pousse de 6 % vers le ruban ;
- `sweep` (0 à 1 pendant 1,2 s au zéro) déclenche un passage unique des quatre bandes géantes de la transition sur l'écran (même dessin que la transition, sans éclair) ;
- `phase_offset` n'est plus utilisé par le shader (le cycle de dessin garde sa vitesse).

## Contraintes

- Garder l'infrastructure du lot a242fe5 : source native `shader_source.rs`, corps commun `shaders/faisceau/corps.hlsli` partagé avec la page WebGL d'outillage, effet `faisceau.effect`, repli couleur unie si l'effet ne compile pas. Pas de nouvel `unsafe`.
- Coût : quelques dixièmes de milliseconde de GPU par image en 1080p60 sur une RTX 3080. Les distances aux chemins doivent rester analytiques ou bornées (pas de boucle sur des centaines d'échantillons par pixel). Le bruit de brume et le grain peuvent être procéduraux simples.
- Aucun texte, aucune police, aucune image tierce. Aucun nom ni vocabulaire du jeu de référence.
- Tests : l'utilisateur autorise l'adaptation des tests existants du shader Faisceau (projet Playwright `shader`, et tests Faisceau qui vérifient l'ancien dessin) au nouveau dessin. Tout autre test existant reste intouché.
- Affiches (`themes/faisceau/*.jpg`, `transitions/faisceau/poster.png`) régénérées depuis le shader.

## Vérification

- Playwright (Linux, WebGL logiciel) : le corps commun compile ; aux instants clés (par exemple début 2, 9 et 18 s ; pause 4, 12 et 22 s ; fin 3, 10 et 15 s ; transition 0,3, 0,57 et 0,9 s), l'image du shader ressemble à celle de la référence (écart moyen par pixel sous un seuil à fixer, mesuré sur des images réduites), couleurs des bandes exactes en des points de contrôle, couverture totale à 570 ms, boucles périodiques, `tighten` et `sweep` visibles.
- Vidéo de comparaison côte à côte (référence à gauche, shader WebGL à droite, 1280x720, 30 images/s) des trois écrans et de la transition, dans `/tmp/envoi/Faisceau sable comparaison.mp4`.
- CI complète verte, release publiée, installateur contenant les fichiers du shader.
- À tester sous Windows par l'utilisateur : rendu à l'antenne identique à l'aperçu, compte à rebours (vent et poussée dans les dix dernières secondes, passage des bandes au zéro), transition entre deux scènes, coût GPU.
