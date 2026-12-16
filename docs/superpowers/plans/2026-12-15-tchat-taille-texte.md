# Plan : taille du texte du tchat à l'antenne

Cahier : `docs/superpowers/specs/2026-12-15-tchat-taille-texte-design.md`.

Contrainte : aucun test existant n'est modifié. Les tests existants construisent `ChatLayerDto { shown, x, y, w, h }` et `RenderRequest { .. }` par littéral, et le contrat de `unit-main.spec.ts` compte 60 commandes : ni champ ajouté à ces structures, ni commande ajoutée.

1. Cœur (`studio_core::chat`) : constantes (75 à 200 %, pas de 5, défaut 100) et `clamp_text_scale`.
2. Rendu (`chat-render`) : `Style::scaled(pourcent)` multiplie texte, interligne, emotes, badges (pas la marge, le fondu ni le rayon) ; `ChatRenderer::set_text_scale` (100 par défaut, donc les appels existants sont inchangés).
3. Application : `tchat.json` garde `shown x y w h` et gagne `textScale` (absent : 100) ; `ChatLayerFullDto` (boîte aplatie + `textScale` facultatif) porté par les commandes existantes `get_chat_layer` / `set_chat_layer` ; `ChatOverlay::set_text_scale` redessine ; `Core::get/set_chat_text_scale`.
4. src-tauri : les deux commandes existantes prennent et rendent `ChatLayerFullDto` (changement minimal, vérifié par la CI Windows).
5. Interface : la ligne Tchat devient dépliable ; son panneau contient « Taille du texte » (libellé, valeur en %, curseur 75 à 200 pas 5, dessin de la section Vidéo) ; envoi par `set_chat_layer` avec `textScale`.
6. Tests : cœur, rendu (150 % : interligne et emote x 1,5 à un pixel près, boîte inchangée ; 100 % : image identique à celle d'avant), application, interface (nouveau fichier `tchat-taille.spec.ts`).
7. Critères, portes humaines, décisions, état ; un commit ; CI.
