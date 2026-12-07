# Mise à jour de l'application : plan

Spec : `docs/superpowers/specs/2026-12-07-mise-a-jour-design.md`.

1. Vérifier dans la documentation : installateur NSIS de Tauri (arguments, mode d'installation), champ `digest` des assets GitHub, inscription de la version.
2. Tests Rust d'abord (`crates/app/tests/update.rs`), puis `crates/app/src/update.rs` : numéros de version, lecture de `releases/latest`, contrôle taille et SHA-256, machine d'états (`Updater`), planification (1 min, puis 24 h).
3. Application : `AppHost` porte l'`Updater` ; commandes `get_update`, `check_update`, `install_update` (contrat 33 vers 36) ; planification lancée au démarrage de l'enveloppe ; l'installateur est lancé par `std::process::Command` (`/S /UPDATE /R`) puis l'application quitte.
4. Interface : point sur Paramètres, ligne « Mettre à jour vers v0.1.N » en tête du menu, ligne « Rechercher une mise à jour », API simulée, tests Playwright (bureau et iPad).
5. Workflow : script testable `tools/release/decider.sh` (publier ou non, d'après la liste des fichiers changés depuis le commit de la dernière version), jobs `decide` et `publier`, version `0.1.N` inscrite à la construction, installateur à nom stable.
6. Orchestrateur : critère C43, porte humaine 26, DECISIONS.md, STATE.md, README.
