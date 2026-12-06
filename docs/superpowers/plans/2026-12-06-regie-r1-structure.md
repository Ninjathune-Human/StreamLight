# Régie, lot R1 : structure et habillage. Plan de réalisation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Donner à la fenêtre principale la structure et l'habillage de la maquette « Régie, évolution » validée, avec les fonctions existantes seulement.

**Architecture:** Lot d'interface pure (`ui/src/main`). Aucune commande ajoutée ni modifiée, aucun fichier Rust touché. La page devient une grille pleine fenêtre : barre du haut, Plan et Résultat séparés par un séparateur déplaçable, bande de scènes, console à droite. La logique nouvelle (séparateur, balistique des vumètres, état du flux, schéma des vignettes) va dans des modules purs testés à part.

**Tech Stack:** TypeScript, esbuild, CSS, Playwright (projets `unit`, `main-desktop`, `main-ipad`, `main-ipad-paysage`), police `@fontsource-variable/archivo` 5.3.1.

**Spec:** `docs/superpowers/specs/2026-12-06-reprise-regie-design.md` (sections 1 à 3 et 6, lot R1). Maquette de référence, valeurs exactes en styles en ligne : `docs/superpowers/specs/2026-12-06-reprise-regie-maquette.dc.html`.

## Global Constraints

- Hors périmètre de R1 : tchat sur PC, tuile « ajouter une scène », oeil des calques, niveaux par canal du moteur, thème clair, page de tchat de l'iPad (elle garde ses polices). Aucun contrôle sans effet n'est affiché.
- Thème sombre seulement : `color-scheme: dark`, plus de jetons clairs ni de `prefers-color-scheme`.
- Jetons : châssis `#232528`, puits (console) `#1a1b1d`, relief `#2e3136`, filet `#383b40`, texte `#eceef0`, texte secondaire `#a9aeb5`, antenne `#ff4433`, accent `#a98bff`, niveaux `#45e08f` `#ffc247` `#ff4433`.
- Le rouge `#ff4433` ne sert qu'à l'antenne, au micro ou au son coupé, et au haut des vumètres. L'accent `#a98bff` sert à la sélection, au focus et au bouton « Démarrer le direct ».
- Une seule famille : Archivo variable (graisse 100 à 900, largeur 62 à 125), fichier `archivo-latin-wdth-normal.woff2`, servie en local (CSP inchangée). Plus aucune référence à Fraunces ni à Inter dans `dist/main`. `font-variant-numeric: tabular-nums` sur les valeurs.
- Aucune rubrique en capitales espacées. ON AIR est la seule mention en capitales.
- Bouton selon le cahier des charges design, chapitre 2 : pilule, 36 px à la souris, 44 px sous `@media (pointer: coarse)`, contour par `box-shadow: inset`, libellé dans un `<span>`, zone de clic d'au moins 44 px. La pilule est réservée aux commandes ; vignettes, cadres et champs ont un rayon de 8 px au plus.
- Une même commande garde sa place dans toutes les largeurs de fenêtre. Tout menu qui se déplie garde son encoche.
- Rien de la page ne se dessine sur le rectangle de la vidéo native ; le masquage existant sous un menu ou une boîte de dialogue est conservé.
- Souris, clavier, tactile et stylet pour tout nouveau contrôle. `prefers-reduced-motion` respecté.
- Textes en français, sans tiret cadratin ni emoji. `unsafe` inchangé. Contrat à 28 commandes inchangé.
- Chaque tâche laisse `npm run typecheck`, `npm run test:unit` et `npm run test:main` verts. Les tests de position existants sont adaptés à la nouvelle structure, jamais supprimés sans équivalent.

## Review Focus

1. Fenêtre très large ou très basse (2560 x 1080, 3440 x 1440, 1280 x 600) : la vidéo ne déborde pas, aucun défilement horizontal, le Résultat reste entier à l'écran.
2. Position de séparateur enregistrée invalide (texte, `NaN`, hors bornes, stockage indisponible) : retour à 0,36 sans erreur.
3. Échelle d'affichage 125 % et 150 % : après un glisser du séparateur, le rectangle envoyé par `set_result_frame` vaut le rectangle du cadre multiplié par `devicePixelRatio`.
4. Douze scènes ou un nom de scène de 60 caractères : la bande défile, les vignettes gardent leur taille, le nom est coupé par des points de suspension.
5. Niveaux absents (`available: false`), hors de 0 à 1 ou `NaN` ; spectateurs `null` ; débit à 0 en direct : affichage défini, sans exception.

---

### Task 1 : Jetons, Archivo, bouton

**Files:**
- Modify: `ui/package.json` (ajouter `@fontsource-variable/archivo` `5.3.1`, retirer `@fontsource/fraunces` et `@fontsource/inter` seulement si `build-chat.mjs` ne les utilise pas ; sinon les garder pour le tchat)
- Modify: `ui/build-main.mjs` (liste `fonts`)
- Modify: `ui/src/main/main.css` (`:root`, `body`, `.btn`, `.titre`, `.rubrique`, `.config-titre`, `.fermeture-titre`, `.bloque h2`, `.lien`)
- Test: `ui/tests/main.spec.ts`

- [ ] **Step 1 : test qui échoue.** « habillage : Archivo, sombre seul, bouton de 36 px à la souris » : `getComputedStyle(body).fontFamily` commence par `Archivo` ; `document.fonts.check('600 16px Archivo')` vrai ; fond de `body` `rgb(35, 37, 40)` y compris avec `colorScheme: 'light'` émulé ; hauteur de `#ajouter-bouton` 36 px en `main-desktop`, 44 px en `main-ipad` ; aucune règle calculée ne contient `Fraunces` ni `Inter` pour `h1`, `h2`, `.btn`.
- [ ] **Step 2 :** lancer, constater l'échec.
- [ ] **Step 3 :** `build-main.mjs` : une seule face `@font-face{font-family:Archivo;font-style:normal;font-weight:100 900;font-stretch:62% 125%;font-display:block;src:url(fonts/archivo-latin-wdth-normal.woff2) format("woff2")}`. `main.css` : jetons des contraintes globales, `--sans` seul, `.btn{--btn-h:2.25rem}` et `@media (pointer:coarse){.btn{--btn-h:2.75rem}}`, variante principale en accent (`--accent:#a98bff; --on-accent:#150d2b`), titres en Archivo 600 à 650.
- [ ] **Step 4 :** tests verts, puis `git commit`.

### Task 2 : Structure pleine fenêtre

**Files:**
- Modify: `ui/src/main/index.html` (`#corps` et son contenu ; `.entete`)
- Modify: `ui/src/main/main.css` (mise en page)
- Modify: `ui/src/main/main.ts` (seulement les sélecteurs déplacés)
- Test: `ui/tests/main.spec.ts`

**Interfaces:**
- Produces: structure `#app > header.entete`, `#regie` (grille : `main#atelier` et `aside#console`), dans `#atelier` : `#vues` (grille `#vue-plan`, `#separateur`, `#vue-resultat`) puis `nav#scenes`. Les identifiants existants (`#cadre`, `#resultat-cadre`, `#resultat-detacher`, `#ajouter-bouton`, `#direct`, `#scenes`, `#on-air`) sont conservés.

- [ ] **Step 1 : tests qui échouent.** (a) à 2560 x 1080, largeur de `#resultat-cadre` d'au moins 1100 px et `document.documentElement.scrollWidth <= innerWidth` ; (b) à 1440 x 900 et 1280 x 600, bas de `#resultat-cadre` et bas de `#scenes` dans la fenêtre, pas de défilement vertical de la page ; (c) à 820 x 1180 (iPad portrait), ordre vertical : Résultat, Scènes, Mixeur, Plan ; (d) `#ajouter-bouton` est dans l'en-tête de `#vue-plan`, `#direct` reste à droite de la barre du haut dans les trois largeurs.
- [ ] **Step 2 :** constater l'échec.
- [ ] **Step 3 :** `#app` sans `max-inline-size`, hauteur `100dvh`, colonne flex. `#vues` : `grid-template-columns: minmax(0, var(--plan)) 12px minmax(0, var(--resultat))`, avec `--plan: .36fr; --resultat: .64fr` (`fr` ne s'emploie pas dans `calc()`). Les cadres 16:9 se dimensionnent par la place disponible en largeur et en hauteur (conteneur en `container-type: size`, largeur `min(100cqw, 100cqh * 16 / 9)`), plus par `calc((100dvh - 380px) ...)`. La marge grise `.scene-zone` autour du Résultat disparaît (le Plan garde la place de ses poignées). Console : `#console` 320 px, fond puits, rayon 16 px, marge 12 px. Sous 960 px : une colonne, ordre du test (c) par `order`.
- [ ] **Step 4 :** adapter les tests de position existants (C18, C35) aux nouveaux emplacements, tout vert, `git commit`.

### Task 3 : Séparateur déplaçable et mémorisé

**Files:**
- Create: `ui/src/main/split.ts`
- Modify: `ui/src/main/index.html` (`<button id="separateur" type="button" aria-label="Redimensionner le plan et le résultat. Double-clic : parts égales">`), `ui/src/main/main.css`, `ui/src/main/main.ts`
- Test: `ui/tests/unit-main.spec.ts`, `ui/tests/main.spec.ts`

**Interfaces:**
- Produces: `export const SPLIT_DEFAUT = 0.36; SPLIT_MIN = 0.24; SPLIT_MAX = 0.7;` `export function bornerSplit(v: unknown): number` (nombre fini borné, sinon `SPLIT_DEFAUT`) ; `export function lireSplit(s: Pick<Storage, 'getItem'> | null): number` ; `export function ecrireSplit(s: Pick<Storage, 'setItem'> | null, v: number): void` (clé `streamlight.split`, toute exception avalée).

- [ ] **Step 1 : tests unitaires qui échouent.** `bornerSplit('abc')`, `bornerSplit(NaN)`, `bornerSplit(null)` valent 0,36 ; `bornerSplit(0.1)` vaut 0,24 ; `bornerSplit(0.9)` vaut 0,7 ; `lireSplit(null)` vaut 0,36 ; `lireSplit` sur un stockage dont `getItem` lève vaut 0,36 ; `ecrireSplit` sur un stockage dont `setItem` lève ne lève pas.
- [ ] **Step 2 : tests Playwright qui échouent.** Glisser `#separateur` de 200 px vers la droite à la souris, puis au doigt (`main-ipad-paysage`, `@paysage`) : `#vue-plan` s'élargit d'environ 200 px (tolérance 4) ; flèche droite au clavier : plus 2 % ; double-clic : parts égales ; après rechargement la position est gardée ; le dernier `set_result_frame` reçu par le mock vaut `getBoundingClientRect()` de `#resultat-cadre` multiplié par `devicePixelRatio`, testé aussi avec `deviceScaleFactor: 1.5`.
- [ ] **Step 3 :** `split.ts`, puis dans `main.ts` : `pointerdown` avec `setPointerCapture`, `pointermove`, `pointerup`, `pointercancel`, `keydown`, `dblclick` ; écrire `--plan` et `--resultat` sur `#vues` (`<v>fr` et `<1 - v>fr`) ; enregistrer à la fin du geste. `touch-action: none` sur `#separateur`, zone de 44 px en tactile par `::before`.
- [ ] **Step 4 :** vert, `git commit`.

### Task 4 : ON AIR sur le Résultat, durée et état du flux

**Files:**
- Create: `ui/src/main/flux.ts`
- Modify: `ui/src/main/index.html` (déplacer `#on-air` dans `#vue-resultat`, juste au-dessus de `#resultat-cadre` ; ajouter `#duree` dans la barre du haut et `#flux` sous le cadre ; retirer `#stats-bouton` et `#stats-panneau`)
- Modify: `ui/src/main/main.css`, `ui/src/main/main.ts` (`paintStats`, `renderDirect`)
- Test: `ui/tests/unit-main.spec.ts`, `ui/tests/main.spec.ts`

**Interfaces:**
- Produces: `export type EtatFlux = 'hors-antenne' | 'stable' | 'pertes' | 'debit-nul';` `export interface Mesure { t: number; debitKbps: number; perdues: number }` `export function etatFlux(enDirect: boolean, mesures: readonly Mesure[]): EtatFlux` : hors direct `hors-antenne` ; débit à 0 sur toutes les mesures des 5 dernières secondes (au moins deux mesures) `debit-nul` ; images perdues en hausse sur les 10 dernières secondes `pertes` ; sinon `stable`. `export function courbe(mesures: readonly Mesure[], largeur: number, hauteur: number): string` (points d'une polyligne SVG, 60 mesures au plus, chaîne vide sous deux mesures).

- [ ] **Step 1 : tests unitaires** des quatre états et de `courbe` (0, 1, 2 et 80 mesures ; débit constant : ligne horizontale à mi-hauteur).
- [ ] **Step 2 : tests Playwright.** `#on-air` : même largeur que `#resultat-cadre` (tolérance 1 px), bas collé au haut du cadre, hauteur 34 px, fond `rgb(255, 68, 51)` en direct et `rgb(46, 49, 54)` hors antenne, `role="status"`, libellé « En direct » ou « Hors antenne » ; aucun recouvrement entre `#on-air` et le rectangle envoyé par `set_result_frame`. `#duree` affiche `00:00:00` hors antenne et la durée du mock en direct. `#flux` visible sans clic : libellé d'état, débit, images perdues, spectateurs (« inconnu » si `null`) ; images par seconde, processeur et carte graphique absents quand le moteur renvoie `null`.
- [ ] **Step 3 :** réaliser. Libellés : « Hors antenne », « Flux stable », « Images perdues », « Débit nul ». Pastille grise, verte, ambre, rouge, toujours doublée du libellé. ON AIR : Archivo 800, largeur 125 %, 16 px, interlettrage 0,34 em.
- [ ] **Step 4 :** reformuler C33 dans `orchestrator/criteria.md`, vert, `git commit`.

### Task 5 : Bande de scènes en vignettes

**Files:**
- Create: `ui/src/main/vignette.ts`
- Modify: `ui/src/main/main.ts` (`buildSceneBar`, `syncSceneBar`, `chooseScene`), `ui/src/main/main.css`
- Test: `ui/tests/unit-main.spec.ts`, `ui/tests/main.spec.ts`

**Interfaces:**
- Consumes: `posterOf(theme, clip)` existant.
- Produces: `export interface Vignette { affiche: { theme: string; clip: string } | null; blocs: { type: 'screen' | 'webcam' | 'text' | 'countdown'; x: number; y: number; w: number; h: number }[] }` `export function vignetteDe(scene: Scene): Vignette` (affiche du Fond s'il existe ; blocs = autres éléments, dans l'ordre d'empilement, en fractions de 0 à 1). `export function sceneDeTouche(key: string, n: number): number | null` (touches `1` à `9`, `null` au-delà du nombre de scènes).

- [ ] **Step 1 : tests unitaires** de `vignetteDe` (scène avec Fond, sans Fond, vide) et de `sceneDeTouche`.
- [ ] **Step 2 : tests Playwright.** Chaque scène est un `button.scene-btn` avec vignette 16:9 de 164 px de large, numéro, nom ; scène choisie `aria-pressed="true"`, contour blanc hors antenne et rouge avec point rouge en direct ; touche `2` hors champ de saisie : deuxième scène ; touche `2` dans `#outil-champ` : rien ; douze scènes simulées : la bande défile, vignettes toujours de 164 px ; nom de 60 caractères coupé ; l'avertissement de webcam absente reste visible sur sa vignette.
- [ ] **Step 3 :** réaliser d'après la maquette (rayon 8 px, survol qui soulève de 3 px sous `@media (hover: hover)`).
- [ ] **Step 4 :** vert, `git commit`.

### Task 6 : Calques et réglage de l'élément

**Files:**
- Modify: `ui/src/main/index.html` (`#calques` sous `#scene-zone`, puis `.outils` existant), `ui/src/main/main.css`, `ui/src/main/main.ts` (`renderItems`, `syncSelection`, `select`, `renderTools`)
- Test: `ui/tests/main.spec.ts`

- [ ] **Step 1 : tests qui échouent.** `#calques` liste un rang par élément de la scène, le plus haut dans l'empilement en premier, avec le libellé de `itemLabel` et un détail (thème pour le Fond, durée pour le compte à rebours, « Texte », « Écran », « Webcam ») ; cliquer un rang sélectionne l'élément dans le Plan et inversement (`aria-current="true"` sur le rang) ; Échap désélectionne ; le réglage (champ, Miroir, Thème, Supprimer) apparaît sous la liste, au même endroit quel que soit l'élément ; rang de 42 px à la souris, 44 px en tactile ; aucun bouton d'oeil.
- [ ] **Step 2 :** réaliser. Rang sélectionné : fond `rgba(169, 139, 255, .14)`, contour intérieur `rgba(169, 139, 255, .5)`. Sélection dans le Plan et poignées en accent `#a98bff`.
- [ ] **Step 3 :** vert, `git commit`.

### Task 7 : Console, tranches et vumètres

**Files:**
- Create: `ui/src/main/vumetre.ts`
- Modify: `ui/src/main/index.html` (`.mixeur`), `ui/src/main/main.css`, `ui/src/main/main.ts` (`setupSlider`, `paintMute`, `buildVu`, `paintVu`, `startLevels`)
- Test: `ui/tests/unit-main.spec.ts`, `ui/tests/main.spec.ts`

**Interfaces:**
- Consumes: `Levels { available, mic, desktop, micMuted, desktopMuted }` inchangé (une valeur par source).
- Produces: `export interface EtatVu { niveau: number; crete: number; creteT: number }` `export function avancerVu(e: EtatVu, mesure: number, now: number): EtatVu` : mesure non finie ou hors bornes ramenée dans 0 à 1 ; montée immédiate ; descente de 0,67 par seconde (40 dB par seconde sur 60 dB) ; crête tenue 900 ms puis descente de 0,25 par seconde. `export function dbDe(v: number): string` (« silence » à 0, sinon arrondi de `-60 + v * 60` suivi de ` dB`).

- [ ] **Step 1 : tests unitaires** de `avancerVu` (montée, descente après 100 ms, crête tenue à 800 ms et relâchée à 1000 ms, `NaN`, 3, -1) et de `dbDe`.
- [ ] **Step 2 : tests Playwright.** Deux tranches côte à côte (Micro, Jeu) : curseur vertical (`input[type=range]`, flèches haut et bas, glisser au doigt), deux barres de niveau segmentées par tranche alimentées par la même valeur, repère de crête, graduation 0, 6, 12, 24, 48, valeur de crête en dB, bouton de coupure à libellé « Actif » ou « Coupé » avec `aria-pressed`, rouge quand coupé ; `available: false` : barres à zéro et « pas de signal » ; `role="meter"` avec `aria-valuenow` en dB ; cible du curseur d'au moins 44 px de large.
- [ ] **Step 3 :** réaliser d'après la maquette : barres de 9 px, segments par `repeating-linear-gradient` de 4 px et 2 px, dégradé vert jusqu'à 66 %, ambre jusqu'à 86 %, rouge au-delà, couche éteinte à 15 %, découpe par `clip-path`. Animation par `requestAnimationFrame` seulement quand une barre ou une crête bouge.
- [ ] **Step 4 :** reformuler C32, vert, `git commit`.

### Task 8 : Menu Paramètres unique

**Files:**
- Modify: `ui/src/main/index.html` (déplacer `#reglages-bouton` dans la barre du haut, à gauche de `#direct` ; y ranger Caméra, Micro, « Couper le micro en Pause » et le jumelage iPad ; retirer `#ipad-bouton`), `ui/src/main/main.css`, `ui/src/main/main.ts` (menus)
- Test: `ui/tests/main.spec.ts`

- [ ] **Step 1 : tests qui échouent.** Un seul bouton « Paramètres » avec encoche, à la même place dans les trois largeurs ; son panneau contient Caméra, Micro, « Couper le micro en Pause », iPad (code QR, adresse, « Copier l'adresse ») ; plus de bouton « iPad » ni « Statistiques » ailleurs ; le panneau ouvert masque la vidéo native s'il la recouvre (comportement C35) ; Échap ferme et rend le focus au bouton.
- [ ] **Step 2 :** réaliser, vert, `git commit`.

### Task 9 : Critères, porte humaine, captures

**Files:**
- Modify: `orchestrator/criteria.md` (C37 « Régie R1 » : commandes de test de ce lot ; C18, C27, C30 reformulés si leurs libellés changent), `orchestrator/human-gates.md` (porte 20), `orchestrator/DECISIONS.md` (une ligne), `ui/screenshots/*`

- [ ] **Step 1 :** porte 20, sous Windows : la vidéo suit le séparateur sans décalage à 100, 125 et 150 % ; à 2560 px de large la vidéo dépasse 1100 px ; ON AIR collé à la vidéo, rouge en direct ; état du flux juste pendant un direct ; vumètres vivants à la voix ; position du séparateur gardée après relance ; touches 1 à 6 ; lisibilité d'Archivo à 100 % d'échelle.
- [ ] **Step 2 :** `orchestrator/run-checks.sh` complet vert, captures régénérées, `git commit`, `git push streamlight HEAD:main`.
