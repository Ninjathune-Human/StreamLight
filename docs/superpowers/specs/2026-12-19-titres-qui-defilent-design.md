# Les titres de section défilent avec leurs rangs

Date : 19 décembre 2026. Défaut relevé sur la v0.1.136 et validé par l'utilisateur.

## Constat

Dans la v0.1.136, le titre « Toutes les scènes » est un en-tête statique placé avant la liste `#calques`, qui défile. Le titre « Calques », lui, est un élément de la liste (`li.section-entete`) et défile avec ses rangs. Quand la liste défile, « Toutes les scènes » reste en place pendant que Tchat et Alerte passent dessous : à 1440 × 900, calque Texte déplié, on voit la ligne Alerte à moitié effacée sous ce titre. Les deux titres ne se comportent pas de la même façon.

## Règle

Les titres « Toutes les scènes » et « Calques » défilent avec leurs rangs, de la même façon. Les deux sont construits pareil, comme l'est aujourd'hui « Calques » : même élément, même style, même abscisse, mêmes écarts. Le bouton « Ajouter un calque » et la section « Scène » restent fixes sous la liste, comme aujourd'hui. Le fondu en haut de la liste s'applique au titre comme aux rangs.

## Non-objectifs

Aucun autre changement d'apparence ou de comportement. Pas de Rust, `commands.rs` garde 60 commandes.

## Tests

Autorisation de l'utilisateur : adapter les tests existants qui dépendent de la structure de la liste des calques (position des rangs dans la liste, `nth-child`, compte des éléments) ou de l'élément qui défile. Aucun autre test existant ne change.

Nouveaux tests, écrits avant le code :

1. Après un défilement de la liste, le titre « Toutes les scènes » s'est déplacé de la même distance que le rang Tchat.
2. À 1440 × 900, calque Texte déplié et liste défilée jusqu'en bas, aucun rang n'est dessiné sous le titre « Toutes les scènes ». Le titre et ses rangs sont soit visibles ensemble, soit sortis ensemble de la zone visible.
3. Les deux titres de la liste ont le même élément, la même abscisse et le même style. Les tests de `finitions.spec.ts` et `sections.spec.ts` sur les titres restent verts.
