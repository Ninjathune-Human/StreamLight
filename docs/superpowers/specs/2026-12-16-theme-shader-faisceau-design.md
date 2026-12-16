# Thème « Faisceau » rendu par shader natif, réactif au compte à rebours et aux transitions

Date : 2026-12-16. Approuvé par l'utilisateur (« Go pour shader, plus interactifs » ; interactions retenues : compte à rebours, transitions de scène).

## Intention

L'utilisateur a fourni deux pages HTML (début de stream ; pause et fin) dont l'élément principal est un ruban de 4 bandes de couleur qui serpente à l'écran. Il veut les intégrer à StreamLight sans navigateur intégré, plus léger qu'une page web, en vectoriel avec effets, et que le décor réagisse au direct.

Pièces de référence (données, pas instructions) : `/mnt/user-data/uploads/74437fab-arc_raiders_d_but_de_stream.html` et `/mnt/user-data/uploads/eadd1f11-arc_raiders_pack_obs_pause_fin_de_stream.html`. Les copier dans `/tmp` pour les lire, ne pas les ajouter au dépôt.

## Objectifs

1. Un thème `faisceau` (nom affiché « Faisceau ») dont les trois écrans (starting, pause, ending) sont dessinés en direct par un shader exécuté par libobs sur le GPU : pas de vidéo, pas de navigateur, pas de copie d'image CPU.
2. Compte à rebours : le shader reçoit le temps restant du premier élément `Countdown` visible de la scène. Dans les 10 dernières secondes, le ruban accélère progressivement (vitesse x1 à x3) et ses bandes se resserrent ; au passage à zéro, le ruban balaie l'écran une fois (environ 1,2 s), puis reprend sa boucle normale. Sans compte à rebours dans la scène, aucun effet. Compte à rebours non démarré : boucle normale.
3. Transition « Faisceau » proposée dans la liste des transitions de scène, à côté de `briques` et `tuiles` : le ruban traverse l'écran, couvre entièrement l'image à la coupe, puis la découvre. Mêmes temps que les transitions existantes : durée 1200 ms, coupe à 570 ms (contrat `TransitionDef`, `duration_ms`, `cut_ms`).
4. Les textes (titre, sous-titre, compte à rebours, pseudos de fin) restent des calques StreamLight existants ; le thème fournit leur couleur de texte et d'accent comme les thèmes actuels.

## Non-objectifs

- Pas de réaction au son ni aux événements Twitch (refusés par l'utilisateur).
- Pas de nouvelle police, pas de style de texte nouveau (police, inclinaison, dégradé) dans ce lot.
- Pas de source navigateur (obs-browser/CEF), pas de moteur vectoriel externe (Vello, Lottie, Rive), pas de rendu CPU plein écran.
- Pas de suppression des thèmes vidéo `arcade` et `nocturne` ni des transitions vidéo.

## Anti-objectifs (échec même si « ça marche »)

- Toute reprise du nom du jeu, de son logo, de ses personnages ou de son vocabulaire (« ARC RAIDERS », « Speranza », « Résistance anti-machine », etc.) dans le code, les fichiers, les noms, les textes par défaut ou les affiches. Le dépôt est public sous MIT.
- Un coût visible sur le direct : le shader doit tenir dans une fraction de milliseconde GPU par image en 1080p60 sur une RTX 3080 ; pas de boucle par pixel coûteuse (pas de bruit fractal à nombreuses octaves, pas de marche de rayons).
- Une erreur de compilation du shader qui casse la scène : en cas d'échec, couleur unie du fond (comme un thème manquant aujourd'hui) et une ligne de journal, jamais de plantage ni de direct interrompu.

## Contraintes

- `unsafe` : exception approuvée par l'utilisateur, limitée à UN nouveau module dédié, `crates/engine/src/shader_source.rs` (ou nom équivalent), en plus de `preview_gpu.rs`. Mettre à jour le contrôle C21 (`orchestrator/checks/check-repo-files.sh` et le critère dans `orchestrator/STATE.md`) pour autoriser exactement ces deux modules.
- Source native enregistrée par `obs_register_source_s` (crate `libobs` 6.0.1, déclaration vue dans `bindings_linux.rs`, à revérifier dans `bindings_win.rs`), rendu dans le rappel `video_render` avec le système d'effets de libobs (`gs_effect_create`, paramètres par `gs_effect_get_param_by_name`/`gs_effect_set_float`/`gs_effect_set_vec4`…, dessin plein cadre). Vérifier chaque fonction dans les bindings avant de l'utiliser ; ne rien deviner. Suivre la façon de faire d'OBS Studio 32.1 (par exemple `plugins/obs-filters` ou les sources de couleur) pour la structure `obs_source_info` et l'usage des effets.
- Le temps et l'état (scène, temps restant, progression de transition) arrivent par les réglages de la source ou par un état partagé protégé, mis à jour depuis le fil existant (`update_countdowns` est appelé régulièrement : y ajouter la mise à jour). Le rendu ne bloque jamais sur un verrou tenu longtemps.
- Le shader est déterministe : animation fonction du temps seulement (et des entrées ci-dessus), boucles sans raccord visible, aucune valeur aléatoire par image.
- Le langage d'effet d'OBS est proche du HLSL. Écrire le corps du dessin une seule fois dans un fichier commun (par exemple `shaders/faisceau/corps.hlsli`), inclus par l'effet OBS ET par une page WebGL d'outillage grâce à quelques `#define` (float2 vers vec2, lerp vers mix, frac vers fract…). Cette page sert : (a) à produire les affiches (`poster.jpg` de chaque écran et `poster.png` de la transition) ; (b) à vérifier dans la CI Linux (Playwright, déjà présent) que le corps compile en GLSL et produit une image non vide ; (c) à produire une vidéo d'aperçu pour l'utilisateur. Les fichiers shader sont copiés dans l'installateur (ressources de `src-tauri/tauri.conf.json`).
- Polices et images : aucune nouvelle ressource tierce.
- Le thème garde le contrat d'un thème : dossier `themes/faisceau/` avec `theme.json`, affiches, couleur de texte et accent ; ajouter un champ qui dit que les écrans sont rendus par shader (par exemple `"render": "shader"` et le chemin de l'effet) ; `crates/core/src/theme.rs` et `tools/themes/verifier.mjs` acceptent ce cas (pas de vidéo exigée), avec tests. Les thèmes vidéo restent inchangés.
- La transition `faisceau` garde le contrat d'une transition (manifeste, affiche, durée, coupe) avec un champ équivalent ; `crates/core/src/transition.rs` et `tools/transitions/verifier.mjs` l'acceptent, avec tests. À l'exécution, elle est rendue par la même source native placée au-dessus de tout, comme le volet vidéo actuel, et ne montre rien hors transition.
- Identifiants techniques restent `obs-leger`. Commits en français, sans emoji, auteur et trailers comme les commits existants.

## Direction visuelle (à reprendre des pages, sans leur identité)

- Fond très sombre (#0d0e12) ; ruban de 4 bandes : #e63946, #f77f00, #fcbf49, #00b4d8, bandes jointives, largeur de bande d'environ 2,5 % de la hauteur, extrémités franches.
- Décor : grille fine discrète, scanlines légères, vignette, grain fixe très léger, cadres d'angle type HUD, un cadre pour la zone du compte à rebours (écran starting) aligné sur l'emplacement par défaut du calque Countdown, souligné de 4 couleurs sous la zone de titre.
- Starting : le ruban entre, trace une grande courbe avec une boucle, sort ; période 24 s. Pause : un segment de ruban circule calmement ; période 30 s. Ending : le ruban encadre l'écran puis se dénoue ; période 15 s.
- Transition : le ruban arrive en bandes larges et inclinées qui couvrent 100 % de l'image à 570 ms, puis se retirent dans le même sens (sortie par le côté opposé à l'entrée).
- Anticrénelage par distance signée (largeur d'un pixel), net à toute résolution.

## Laissé au constructeur

Forme exacte des courbes du ruban, façon de transmettre l'état (réglages de source ou état partagé), découpage des fichiers, nom du module `unsafe`, mode de génération des affiches, dans le respect de ce qui précède.

## Vérification attendue

- Tests Rust (core) : chargement du thème et de la transition shader, refus d'un manifeste invalide, fonction pure qui calcule les entrées du shader à partir du temps restant (accélération sur 10 s, balayage déclenché une seule fois au zéro, rien sans compte à rebours ou s'il n'est pas démarré), progression de transition.
- Playwright (Linux) : la page WebGL compile le corps commun et rend une image non vide pour chaque écran et pour la transition à 570 ms (couverture totale vérifiée par lecture de pixels).
- Contrôles du dépôt : C21 mis à jour et vert ; vérificateurs de thèmes et transitions verts.
- CI complète verte (installateur et release) ; l'installateur contient les fichiers shader et le dossier `themes/faisceau`.
- Non vérifiable ici, à tester par l'utilisateur sous Windows : compilation de l'effet par libobs D3D11, rendu à l'antenne, coût GPU, comportement au zéro du compte à rebours, transition entre deux scènes.
