# Format de la sortie vidéo : plan

Spec : `docs/superpowers/specs/2026-12-08-format-sortie-design.md`.

1. Tests d'abord : formats (`crates/core/tests/format.rs`), moteur simulé et fractions en pixels (`crates/engine/tests/engine.rs`), coeur (`crates/app/tests/app.rs`), tchat (`crates/app/tests/chat_overlay.rs`), ligne Format et rapports (`ui/tests/main.spec.ts`).
2. Noyau : `studio_core::format::OutputFormat` (tailles, identifiants).
3. Moteur : méthode `set_output_format` du trait ; `obs.rs` remplace les constantes 1920 x 1080 par `canvas`, reconfigure par `ObsContext::reset_video` hors direct, reconstruit les scènes ; fond et volet en `ScaleOuter`.
4. Coeur : commande `set_output_format`, `sortie.json`, champ `outputFormat` de `get_status`, panneau du tchat redessiné.
5. Interface : ligne Format de Paramètres (inactive en direct, avec sa raison), variables `--ratio` et `--ratio-n`.
6. Orchestrateur : C48, porte 31, DECISIONS, STATE par run-checks.
