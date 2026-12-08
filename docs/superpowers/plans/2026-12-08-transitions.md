# Transitions par scène : plan

Spec : `docs/superpowers/specs/2026-12-07-transitions-design.md` (une transition par scène, jouée à l'arrivée).

1. Tests d'abord : manifeste, catalogue et séquenceur (`crates/core/tests/transition.rs`) ; moteur factice et coeur (`crates/app/tests/app.rs`) ; ligne « Transition » des calques (`ui/tests/main.spec.ts`).
2. Noyau : `crates/core/src/transition.rs` (manifeste, catalogue, séquenceur), champ facultatif `transition` de la scène, `Scene::same_content`.
3. Coeur : `apply_scene` demande le volet, la scène change à la coupe (minuterie de 20 ms), musique et compte à rebours suivent le changement réel.
4. Moteur : repli de la spécification (stinger exclu : pas de canal de sortie sans `unsafe`), source média plein cadre en surimpression, `play_transition`.
5. Interface : ligne « Transition » toujours présente sous « Musique », menu Aucune / Tuiles / Briques dans la rangée d'outils.
6. Livraison : `transitions/` dans l'installateur, `verifier.mjs` en intégration continue, `transitions/*` dans les chemins qui déclenchent une publication.
7. Orchestrateur : C47, porte 30, DECISIONS, STATE par run-checks.
