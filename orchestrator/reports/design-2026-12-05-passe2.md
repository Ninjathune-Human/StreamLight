# Revue de design, passe 2 (2026-12-05)

Captures examinées : ui/screenshots/main (PC, iPad portrait et paysage, iPhone : entete, menu-ajouter, selection) et ui/screenshots/chat (iPad portrait et paysage). Le tchat sur PC et iPhone n'est toujours pas capturé : non évalué.

## Vérification des 3 corrections de la passe 1

- Encoche du menu Ajouter : effective. Le panneau s'ouvre vers le haut, reste dans la fenêtre sur PC, iPad et iPhone (main-desktop-menu-ajouter.png, main-ipad-menu-ajouter.png, iphone-menu-ajouter.png), avec une encoche triangulaire vers le bouton et le chevron tourné vers le haut. Limite : l'encoche est peu visible en thème sombre.
- En-tête iPhone : effective. Titre sur une ligne, pastille Twitch puis bouton Démarrer / Confirmer l'arrêt, dans le même ordre et à droite comme sur PC (iphone-entete.png, iphone-selection.png). Le menu Twitch garde son emplacement (pastille et chevron).
- Poignées tactiles iPhone : partiellement effective. Les poignées ne sortent plus de la zone de scène et sont visibles (iphone-selection.png), mais cinq d'entre elles sont décalées hors du cadre de l'élément (milieux gauche et droit, coins bas) tandis que trois restent sur le cadre : le contour ne se lit plus comme un rectangle.

## Tableau des notes

| Contrainte | Passe 1 | Passe 2 | Justification vérifiable |
|---|---|---|---|
| Sobriété, élégance, minimalisme | 8 | 8 | Palette crème ou noir chaud, un accent, aucun ornement (main-desktop-edition.png, main-ipad-paysage-edition.png). |
| Typographie | 8 | 7 | Hiérarchie Fraunces puis Inter toujours nette (chat/ipad-paysage-options-ouvertes.png), mais le compte à rebours de main-desktop-menu-ajouter-encoche.png affiche des chiffres superposés ("04:59" et "05:00" en double image), alors que la capture iPhone du même écran est propre. |
| Une fonction à un seul endroit | 8 | 8 | Démarrer et Arrêter uniquement dans l'en-tête, Ajouter et Supprimer sous l'aperçu (main-desktop-direct-stats.png). |
| Minimum de boutons et de clics | 8 | 8 | Cinq scènes, Statistiques et iPad repliés, deux curseurs, menu Ajouter à deux entrées (main-ipad-paysage-edition.png). |
| Encoche sur chaque menu déployable, état lisible | 6 | 7 | Ajouter est corrigé, mais le panneau Twitch ("Se connecter à Twitch", main-desktop-webcam-absente-connexion.png) n'a aucune encoche, et la feuille de modération du tchat (chat/ipad-portrait-feuille.png) n'en a pas non plus ; le chevron du bouton Twitch est capturé à mi-rotation ("<"), état ambigu. |
| Même place d'une commande dans tous les modes | 6 | 7 | En-tête corrigé, mais sur iPhone la rangée Ajouter, nom d'élément, Supprimer passe sur deux lignes (iphone-selection.png : Ajouter seul, puis "Webcam" et Supprimer dessous) alors qu'elle tient sur une ligne sur PC et iPad (main-desktop-edition.png). |
| Souris, tactile, stylet | 6 | 7 | Cibles de 44 px, pas de survol obligatoire, poignées désormais dans la zone, mais décalage incohérent des huit poignées sur iPhone (iphone-selection.png) ; la zone de toucher de 44 px n'est pas vérifiable sur capture. |
| Badges et emotes Twitch uniquement | 8 | 8 | Seuls des carrés de badges et d'emotes, aucun avatar ni monétisation ; la feuille de modération n'offre que Bannir, Modérateur, Masquer, Fermer (chat/ipad-portrait-feuille.png). Gabarits colorés, structure seule évaluée. |

## Corrections restantes (notes inférieures à 8)

### 1. Typographie : compte à rebours en double image (7)

Fichier : rendu de l'élément compte à rebours dans l'éditeur (ui/src/main). Vérifier que le texte du compte à rebours n'est dessiné qu'une fois dans l'aperçu (pas un nœud DOM de sélection en plus du canvas) et que le script de capture attend un tick stable (`await page.waitForTimeout(1100)` après le changement de scène) ; la capture iPhone du même écran est propre, donc le défaut est soit un doublon à l'ouverture du menu, soit un artefact de capture à lever par une nouvelle capture.

### 2. Encoche des autres panneaux flottants (7)

Fichier : ui/src/main/main.css et ui/src/chat/chat.css. Réutiliser exactement la règle `::before` déjà posée sur le panneau Ajouter pour le panneau Twitch (encoche vers le haut, alignée sur le bord droit du bouton : `inset-inline-end: 22px`). La feuille de modération du tchat est une feuille modale centrée, elle peut rester sans encoche. Faire aussi attendre la fin de la transition du chevron (`transitionend`) avant la capture pour que l'état soit lisible.

### 3. Rangée Ajouter, nom, Supprimer sur iPhone (7)

Fichier : ui/src/main/main.css, bloc `@media (max-width: 640px)`. Garder la rangée sur une ligne comme sur PC : `.barre-element { flex-wrap: nowrap; }` et `.nom-element { min-inline-size: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }`. Le texte d'aide "Touchez un élément…" doit passer sous la rangée (ou être masqué sur iPhone) au lieu de pousser Supprimer à la ligne.

### 4. Poignées iPhone cohérentes (7)

Fichiers : ui/src/main/main.css (`.item[data-petit="true"] .poignee`) et ui/src/main/geometry.ts. Pour un élément `data-petit`, soit décaler les huit poignées de la même valeur vers l'extérieur, soit, plus minimal et plus sobre, masquer les quatre poignées de milieu (n, s, e, w) et ne garder que les quatre coins décalés en diagonale de la moitié de la poignée ; le redimensionnement latéral se fait alors en gardant les coins. Garder la zone de toucher de 44 px par `::before`.

Toutes les notes >= 8 : non
