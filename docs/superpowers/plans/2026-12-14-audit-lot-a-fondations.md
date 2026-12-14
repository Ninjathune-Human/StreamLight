# Plan : audit UI-UX, lot A (fondations)

Spec : `docs/superpowers/specs/2026-12-13-audit-ui-ux-design.md` (règles communes et lot A, A1 à A7). Un commit, une version. Rien des lots B et C, pas de Rust, pas de `obs.rs` ni de `src-tauri`.

1. Captures « avant » : `/tmp/lot-a/capture.mjs` (PC 1440 x 900, iPad 1024 x 1366, iPhone 390 x 844 ; fiche de scène ouverte, panneau des profils, menu Paramètres, mixeur à quatre tranches avec deux On et deux Off, vue Flux, page de tchat claire et sombre), rejouée à l'identique pour les captures « après » et comparée image par image.
2. Tests d'abord
   - `ui/tests/fondations-statique.spec.ts` (projet `unit`) : tests 1 à 6 du cahier sur `main.css` et `chat.css`, listes d'exceptions écrites en clair (masques, `font-size: 0`, textes de toile et de vignette en `clamp()`, lettres de jaquette, ON AIR en 800), plus la présence des jetons de couleur (A3) et l'absence de grille 24 dans les sources (A5).
   - `ui/tests/fondations.spec.ts` (projets `main-desktop` et `main-ipad`) : test 7 (boîte de vue 20 x 20 et trait rendu de 1,6 px de toutes les icônes d'interface), test 8 (hauteurs 28 ou 36 à la souris, 36 ou 44 au tactile), test 9 (concentricité des menus ouverts).
   - `ui/tests/fondations-tchat.spec.ts` (projet `ipad-portrait`) : test 10 (Archivo par `document.fonts.check`), icônes et hauteurs de la page de tchat.
   - `ui/playwright.config.ts` : les nouveaux fichiers rejoignent les projets existants.
   - Les constater en échec, puis les faire passer.
3. A1 à A4 et A6 dans `main.css` et `chat.css` : jetons dans `:root` (mêmes noms et mêmes valeurs dans les deux feuilles), correspondances du cahier appliquées règle par règle, une règle par ligne conservée, ombres et couleurs nommées par usage.
4. A5 : icônes en grille 20 (mise à l'échelle 20/24 des tracés), une seule règle CSS pose le trait de 1,6 px (`vector-effect: non-scaling-stroke`), les règles de trait par classe disparaissent.
5. A7 : `build-chat.mjs` n'embarque plus qu'Archivo variable (sous-ensemble latin, axe de graisse, paquet déjà présent) ; `page.html` et `page.csp` reconstruits ; le pseudo du tchat reçoit sa couleur par un jeton posé en TypeScript (aucune couleur littérale dans le CSS).
6. Captures « après », différence chiffrée par vue, tableau des écarts voulus.
7. Livraison : critère C61, point humain 44, décisions, `orchestrator/run-checks.sh` vert, un commit, push, CI complète, version publiée vérifiée en ligne.

Limite connue : le rendu réel de `color-mix()` dans les halos et de `vector-effect: non-scaling-stroke` sous WebView2 et Safari d'iOS ne se vérifie que sur appareil.
