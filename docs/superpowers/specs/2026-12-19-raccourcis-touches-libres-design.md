# Raccourcis de scène : touches au choix, chaque appui change de scène

Date : 19 décembre 2026. Suite de `2026-12-19-raccourcis-de-scene-design.md`, livrée en v0.1.142.

## Demande de l'utilisateur

> Pour les touches raccourcis au clavier, n'impose pas la combinaison de touches Ctrl Alt… laisse le choix. De plus si je choisis une combinaison avec un Ctrl, je dois pouvoir rester appuyé sur Ctrl et appuyer sur les touches pour changer de scène. Le fonctionnement actuel est trop restrictif.

L'utilisateur a autorisé l'adaptation des tests existants qui vérifient deux choses : le refus d'une touche seule (« Ajoute Ctrl, Alt ou Maj ») et le filtre qui ignore un second appui du même raccourci pendant 1 s. Aucun autre test existant ne change.

## 1. Touches au choix

Une combinaison valide est faite de zéro, un ou plusieurs modificateurs (Ctrl, Alt, Maj), plus exactement une touche prise en charge qui n'est pas un modificateur. Une touche seule est donc acceptée : `A`, `1`, `F5`, `Numpad1`, `Espace`, etc.

- Le refus `NoModifier` et son message « Ajoute Ctrl, Alt ou Maj » disparaissent, côté Rust (`crates/core/src/shortcut.rs`) comme dans l'interface.
- **Restent refusés, sans changement** :
  - la touche Windows ;
  - les combinaisons réservées par Windows (liste actuelle) ;
  - une forme incorrecte ;
  - une touche non prise en charge ;
  - une combinaison déjà prise par une autre scène.
- **La saisie dans le champ ne change pas** :
  - Échap seule annule ;
  - Retour arrière ou Suppr seules effacent ;
  - ces trois touches ne peuvent donc pas servir seules de raccourci ; avec un modificateur, elles le peuvent.
- **Touches 1 à 9** : leur rôle local ne change pas. Si un raccourci global utilise la même touche, c'est le raccourci global qui l'emporte, car Windows capte la touche. On n'ajoute pas de contrôle de conflit.

## 2. Chaque appui change de scène

Constat, dans le code de `global-hotkey` 0.8.0, `src/platform_impl/windows/mod.rs`, bibliothèque utilisée par `tauri-plugin-global-shortcut` :
- l'enregistrement se fait avec `MOD_NOREPEAT` (ligne 78) : maintenir une combinaison n'envoie qu'un seul appui ;
- le relâchement est détecté en interrogeant, toutes les 50 ms, la seule touche principale (lignes 157 à 170) : relâcher `1` en gardant Ctrl enfoncé produit bien le relâchement de Ctrl + 1.

La garde `PressGuard` (`crates/app/src/global_shortcuts.rs`, utilisée dans `crates/app/src/host.rs`) fait donc double emploi avec Windows. Elle peut en plus ignorer un appui légitime si un relâchement manque.

- On la supprime : **chaque événement d'appui demande la scène**, et les relâchements sont ignorés.
- Résultat attendu : Ctrl maintenu, puis 1, 2, 1, 3 donnent quatre changements de scène dans l'ordre, quel que soit le délai entre les appuis.
- Appuyer sur le raccourci de la scène déjà active garde le comportement actuel du changement vers la même scène.

## 3. Taper du texte dans StreamLight

Une touche seule enregistrée globalement ne s'écrit plus nulle part tant que StreamLight tourne. Sans précaution, renommer une scène ou écrire le texte d'un calque changerait de scène à chaque lettre.

Règle : **les raccourcis globaux sont suspendus quand StreamLight a le focus et que le focus est dans un champ où l'on écrit**, c'est-à-dire :
- `input` de texte : text, search, number et assimilés, hors cases, radios, curseurs et boutons ;
- `textarea` ;
- élément `contenteditable` ;
- le champ de saisie du raccourci.

Ils sont rétablis dès que l'une des deux conditions cesse :
- **focus sorti du champ** : `focusout` ;
- **fenêtre StreamLight qui perd le focus** (`blur` de la fenêtre) : c'est le cas indispensable, celui où l'utilisateur passe au jeu en laissant le curseur dans un champ. Au retour sur la fenêtre (`focus`), la règle est réévaluée.

Mise en œuvre :
- Une seule fonction calcule l'état voulu, `document.hasFocus()` et l'élément actif, et appelle la commande existante `set_scene_shortcuts_suspended` seulement quand cet état change.
- La suspension pendant la saisie d'un raccourci est remplacée par cette règle, puisque le champ du raccourci en fait partie. Il ne doit pas rester deux mécanismes qui se contredisent.

## Hors sujet (ne pas toucher)

- Hauteur de la liste des calques.
- Guillemets du message « sert déjà à « … » ».

Ces deux points attendent l'accord de l'utilisateur.

## Tests

Écrits avant le code et vus en rouge.

Tests existants à adapter (autorisés) :
- `crates/core/tests/shortcut.rs` vers la ligne 35 : les touches seules sont maintenant acceptées.
- `crates/core/tests/shortcut.rs` vers la ligne 81 : `to_plugin_format("KeyA")` renvoie la forme du plugin.
- `crates/app/tests/scene_shortcuts.rs`, test de `PressGuard` (vers la ligne 313) : remplacé par le test ci-dessous.
- `ui/tests/raccourcis.spec.ts` vers la ligne 68 : test unitaire de lecture des touches.
- `ui/tests/raccourcis.spec.ts` vers la ligne 221 : « A » seule est désormais enregistrée et affichée « A ».

Tests à ajouter :
1. Rust, crate `core` :
   - `A`, `1`, `Numpad1`, `F5` et `Espace` sont acceptées seules ;
   - la touche Windows et les combinaisons réservées restent refusées ;
   - `KeyA` sur deux scènes est refusée comme doublon.
2. Rust, crate `app` :
   - la suite appui Ctrl+1, relâchement, appui Ctrl+2, relâchement, appui Ctrl+1 à 10 ms d'intervalle produit trois demandes de scène, dans l'ordre ;
   - deux appuis de Ctrl+1 sans relâchement entre eux produisent deux demandes ;
   - un relâchement seul n'en produit aucune.
3. Playwright, sur le mock :
   - focus dans un champ texte de la fenêtre (le nom de scène ou le texte d'un calque) : la commande de suspension reçoit `true` ; à la sortie du champ, `false` ;
   - champ focalisé puis fenêtre qui perd le focus : `false` ; retour du focus : `true` ;
   - aucun appel redondant tant que l'état ne change pas ;
   - case à cocher ou curseur focalisés : pas de suspension.
