# Thème Faisceau : compositions enchaînées, passages et trois transitions de scène

Date : 2026-12-17. Validé par l'utilisateur au fil des aperçus de la soirée (planches de compositions, vidéos « en séquence », « caméra presque fixe », « trois transitions »), puis « intègre-moi tout ça dans StreamLight ». Remplace le dessin du lot « sable » (spec 2026-12-16-faisceau-sable-design.md) pour les trois scènes du thème et le compte à rebours. La transition de scène « Faisceau » (bandes géantes, lot 13e9b5a) ne change pas.

## Référence qui fait foi

`tools/shaders/faisceau/reference/reference.html` (remplacée dans ce lot) : canvas 2D déterministe, repère logique 1920x1080. Toutes les valeurs se lisent dans ce fichier ; `capturer.mjs` (même dossier) en tire des images.

- `scene(ecran, t, compte, frame)` : écrans `debut`, `pause`, `fin` (scènes starting, pause, ending). Les textes de la page ne servent qu'à l'aperçu : dans StreamLight ce sont des calques, le shader ne dessine aucun texte.
- `window.choisirEnchainement(nom)` : enchaînement entre compositions, `rubans` (défaut), `sable` ou `lumiere`.
- `window.transitionScene(nom, p, t)` : transitions de scène `rubans`, `sable`, `lumiere` (p de 0 à 1, coupe à 0,5).
- `transition(p, frame)` : transition « Faisceau » inchangée.
- `window.balayageZero(p)` : passage du compte à rebours au zéro.
- `film(t, frame)` : aperçu qui enchaîne le tout.

## Compositions

Sept compositions, chacune faite de quatre bandes en droites et arcs tangents : jamais d'angle. Invariant de l'utilisateur : quand des bandes sont parallèles, elles font 58 de large et sont espacées de 20 (une bande occupe 74 % de l'entraxe de 78, rapport du logo). Constructeurs dans la référence : `cLogo`, `cOuverture`, `cConfluence`, `cEpingle`, `cEventail`, `cPartage` (planes) et `SOL` / `cPerspective` (au sol, en perspective).

- Bandes planes : tracé rogné au cadre élargi de 140 (`rogner`), pour qu'elles dépassent toujours du cadre ; la fraction dessinée se mesure sur la longueur rognée.
- Perspective : bandes posées au sol (unités de sol), projetées vers le point de fuite (960, 360), F = 1150 ; la fraction dessinée suit la profondeur en échelle logarithmique, de 0,75 à 60. Le cyan file droit vers le soleil ; les trois autres virent de 28° (arc de rayon 2,5).
- Couleurs, dans l'ordre : `#00c8ff` (cyan), `#18ff4a`, `#ffe600`, `#ff1f3a`. Chaque constructeur dit quelle bande prend quelle couleur.
- Aplats purs : plus de filet sombre autour ni entre les bandes, plus d'ombre portée, pas de néon.

Scènes, chacune bouclant sur 30 s (la boucle de 240 s du moteur reste un multiple) :

| Scène | Compositions (durée) |
| --- | --- |
| starting (`debut`) | Confluence 10 s, Éventail 10 s, Logo 10 s |
| pause | Épingle 15 s, Ouverture 15 s |
| ending (`fin`) | Partage 12 s, Perspective 18 s |

Une seule composition à l'écran à la fois.

## Chorégraphie, caméra, décor

- Dessin : vert à 0 s sur 2,6 s, jaune à 0,26 s sur 2,45 s, rouge à 0,44 s sur 2,3 s, courbe `cubic-bezier(0.77, 0, 0.175, 1)` ; cyan à 2,45 s sur 2,4 s, courbe `cubic-bezier(0.23, 1, 0.32, 1)`, depuis l'autre extrémité de son tracé (sens inverse). Voir `visibles`.
- Caméra presque immobile : rapprochement linéaire de 1 à 1,04 sur toute la composition, centré sur le foyer (moyenne des points des bandes dans le cadre ; le soleil pour la Perspective). Aucun suivi de tête, aucun recul, aucun à-coup. Perspective : hauteur de caméra de 0,9 à 1,0 en douceur sur 8 s. Voir `cameraDe`, `hauteurCamera`.
- Perspective : sol, horizon et halo du soleil en fondu sur 1,2 s à l'entrée ; éclat du soleil quand les bandes touchent l'horizon. Voir `dessinerCompo`.
- Décor : celui du lot sable, inchangé (ciel, soleil voilé, ruines, dunes, brume, grains de sable devant et derrière, grain et vignette), périodique sur 30 s.

## Enchaînement entre compositions (au choix de l'utilisateur)

Pendant les 1,6 dernières secondes d'une composition, un passage l'efface ; il a traversé l'écran à 85 % de sa durée, et la composition suivante part d'un écran propre. Voir `PASSAGES`.

- `rubans` (par défaut) : les quatre bandes (58, écart 20, inclinées de 28° comme le logo) balaient l'écran d'un bloc, cyan en tête ; tout ce qu'elles ont dépassé disparaît.
- `sable` : un front de sable traverse l'écran dans le sens du vent (de droite à gauche) ; le dessin s'effrite en grains devant lui, la poussière retombe derrière.
- `lumiere` : le soleil (1380, 600) s'embrase : halo chaud et traînée horizontale ; le dessin s'efface sous la lumière, qui se retire.

Réglage : un seul choix, propre au thème Faisceau, valable pour ses trois scènes, enregistré dans la configuration. Il se fait dans le menu Thème (pastille de la ligne Fond), sous la liste des thèmes, dans un groupe « Enchaînement » : Rubans, Vent de sable, Éclat de soleil. Ce groupe n'apparaît que si le thème Faisceau est sélectionné, et il garde toujours la même place. Le choix est transmis à la source native par ses réglages, puis au shader. Suivre les menus existants : un clic, choix courant marqué, souris, tactile et stylet.

## Trois transitions de scène

Nouvelles transitions `rubans`, `sable` et `lumiere`, nommées « Rubans », « Vent de sable » et « Éclat de soleil ». Elles se placent dans le menu Transition après Glissement, avec le même modèle de manifeste que `faisceau` : dossier `transitions/<id>/`, `render: shader`, `effect: faisceau`, `duration_ms: 1600`, `cut_ms: 800`, affiche régénérée depuis le shader. À la coupe, l'écran est entièrement couvert ; avant et après, la transition est transparente hors de ce qu'elle dessine. Voir `TRANSITIONS_SCENE`.

- Rubans : un premier passage du faisceau recouvre de décor (sans ruban) ce qu'il a dépassé ; à la coupe, le décor couvre tout ; un second passage découvre la scène d'arrivée derrière lui.
- Vent de sable : un mur de poussière opaque traverse l'écran avec le vent et le couvre ; après la coupe, il retombe en s'effritant.
- Éclat de soleil : le soleil s'embrase jusqu'au blanc chaud, qui couvre tout à la coupe, puis la lumière se retire.

## Compte à rebours

Choix de l'utilisateur : `tighten` n'est plus dessiné (ni resserrement, ni poussée de caméra, ni vent renforcé) et `phase_offset` reste inutilisé. Au zéro, `sweep` (0 à 1 sur 1,2 s) fait traverser l'écran une fois par le faisceau du passage Rubans, par-dessus la composition, sans rien effacer. Voir `balayageZero`. `ShaderInputs` et ses tests Rust ne changent pas.

## Contraintes

- Garder l'infrastructure : source native `shader_source.rs`, corps commun `shaders/faisceau/corps.hlsli` partagé avec la page WebGL d'outillage, `faisceau.effect`, étape de compilation fxc en CI (moins de 3 s), fichier témoin `.encours`, repli en couleur unie. Pas de nouvel `unsafe`, hors des deux fichiers déjà autorisés.
- Coût : quelques dixièmes de milliseconde de GPU par image en 1080p60 sur une RTX 3080. Distances analytiques aux droites et aux arcs, pour la seule composition courante, avec des longueurs cumulées précalculées. Les tables de géométrie peuvent être produites par un script à partir de la référence ; c'est au choix du constructeur, tant que le rendu reste fidèle.
- Aucun texte, aucune police, aucune image tierce. Aucun nom ni vocabulaire de jeu. Les identifiants gardent `obs-leger`.
- Tests :
  - l'utilisateur autorise l'adaptation des tests du shader Faisceau (projet Playwright `shader`, `ui/tests/shader-faisceau.spec.ts`, et tout test qui vérifie l'ancien dessin Faisceau) ;
  - dans `ui/tests/main.spec.ts`, il autorise seulement l'ajout de Rubans, Vent de sable et Éclat de soleil aux deux listes attendues du menu Transition (lignes 1980 et 4232 au moment de cette spec) ;
  - tout autre test existant reste intouché.
- Affiches régénérées depuis le shader : `themes/faisceau/*.jpg` et `transitions/<id>/poster.png`.

## Vérification

- Playwright (WebGL logiciel) :
  - le corps commun compile ;
  - aux instants clés, l'image du shader ressemble à celle de la référence : chaque composition dessinée et en tenue, chaque passage à mi-course, chaque transition de scène avant, à et après la coupe, le balayage du zéro ;
  - les couleurs des bandes sont exactes en des points de contrôle ;
  - l'écran est propre juste avant chaque nouvelle composition ;
  - l'écran est entièrement couvert à la coupe des trois transitions ;
  - les boucles sont périodiques ;
  - l'enchaînement choisi est bien appliqué.
- Interface : les trois transitions sont dans le menu et enregistrées avec la scène ; le groupe Enchaînement apparaît pour Faisceau, son choix est enregistré, relu et transmis à la source.
- Vidéo de comparaison côte à côte, référence à gauche, shader WebGL à droite, 1280x720 à 30 images/s : `/tmp/envoi/Faisceau compositions comparaison.mp4`.
- CI complète verte, release publiée, installateur contenant les fichiers du shader et des trois transitions.
- À tester sous Windows par l'utilisateur :
  - les trois scènes à l'antenne ;
  - le choix d'enchaînement ;
  - les trois transitions de scène ;
  - le balayage au zéro du compte à rebours ;
  - le coût GPU.
