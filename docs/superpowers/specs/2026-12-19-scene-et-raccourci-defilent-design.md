# « Scène » et « Raccourci » défilent avec la liste ; guillemets insécables

Date : 19 décembre 2026. Corrige deux défauts de la v0.1.142, validés par l'utilisateur (« Ok »).

L'utilisateur a autorisé l'adaptation des tests existants que ce défilement touche : ceux qui mesurent les sections fixées en bas du panneau et la hauteur de la liste. Aucun autre test existant ne change.

## 1. Une seule zone de défilement sous l'en-tête de la scène

**Constat.** À 1440 × 900, la scène « Démarrage » montre un calque et demi sur trois. Dans `.calques-zone`, seules les lignes de `#calques` défilent. `#ajouter`, `#scene-reglages` (Scène) et `#raccourci-section` (Raccourci) restent fixés sous la liste et lui prennent sa hauteur. Le message de refus du raccourci, quand il s'affiche, en prend encore.

**Voulu.** Sous l'en-tête de la scène (`#fiche-entete`, qui reste fixe), une seule zone défile. Elle contient, dans cet ordre :
1. « Toutes les scènes » et ses lignes ;
2. « Calques » et ses lignes ;
3. « Ajouter un calque » ;
4. « Scène » (Fond, Musique, Transition d'entrée) ;
5. « Raccourci » (Touche, et l'état de refus).

C'est la même logique que pour les titres « Toutes les scènes » et « Calques » en v0.1.137 (`2026-12-19-titres-qui-defilent-design.md`).

**Approche préférée.**
- `#calques` reste le seul conteneur qui défile. Il garde son fondu haut et bas de 16 px (`data-fondu-haut` / `data-fondu-bas`), sa barre masquée et son comportement à la molette et au doigt.
- On y déplace, en derniers éléments, le bouton « Ajouter un calque » et les deux sections, comme les titres de section sont déjà des `li` de `#calques`.
- Le glisser-déposer, les flèches du clavier sur les poignées et le calcul des places ignorent ces éléments. Un calque ne peut pas être déposé après eux.
- Si cette approche se révèle plus fragile qu'un conteneur englobant, le constructeur peut choisir un conteneur unique. Il doit alors garder le même fondu et le même comportement, et le dire dans son rapport.

**Ce qui ne change pas.**
- Les écarts : 24 px avant chaque titre de section.
- Les colonnes : libellés, menus et champs restent à la même place horizontale.
- Les hauteurs de ligne, la charte, les zones de toucher.
- Pas de défilement imbriqué : aucune section n'a son propre ascenseur.
- Quand tout tient, rien ne défile et aucun fondu ne s'affiche. « Scène » suit alors « Ajouter un calque » à 24 px, au lieu d'être collée en bas du panneau ; l'espace libre se trouve sous « Raccourci ».

**Attendu à 1440 × 900 à la souris**, scène « Démarrage » :
- les trois calques et « Ajouter un calque » sont entièrement visibles sans défiler ;
- on atteint Fond, Musique, Transition d'entrée et Touche en faisant défiler.

## 2. Guillemets insécables

Le message « Ctrl + Alt + 1 sert déjà à « Démarrage » » passe à la ligne entre le guillemet ouvrant et le nom.

Correction : une espace insécable (U+00A0) après « et avant », dans les trois messages « sert déjà à » :
- `ui/src/main/main.ts` (vers la ligne 2874) ;
- `ui/src/main/api.ts` (vers la ligne 1302, mock) ;
- `crates/app/src/core.rs` (vers la ligne 1491).

Les autres messages ne sont pas touchés.

## Tests

Écrits avant le code et vus en rouge.

1. À 1440 × 900, souris : les trois lignes de calque de « Démarrage » et « Ajouter un calque » sont entièrement dans la partie visible de la zone, sans défilement.
2. Souris et toucher : un seul conteneur défile.
   - Défilé en bas, « Touche » est entièrement visible et le fondu bas absent.
   - En haut, « Toutes les scènes » est visible et le fondu haut absent.
   - Le titre « Scène » se déplace exactement du même nombre de pixels qu'une ligne de calque quand on fait défiler.
3. Aucune section n'est elle-même un conteneur qui défile : `overflow-y` n'y vaut ni `auto` ni `scroll`.
4. Glisser un calque vers le bas de la zone le place en dernier calque, jamais après « Ajouter un calque » ni dans les sections.
5. Le texte de refus « … sert déjà à « Démarrage » » contient U+00A0 de part et d'autre du nom. À 1440 × 900, le guillemet ouvrant est sur la même ligne que le nom.
6. Rust : le message d'erreur `raccourci_pris` contient les espaces insécables.
