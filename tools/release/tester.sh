#!/usr/bin/env bash
# Test de decider.sh, hors GitHub : chaque cas donne une liste de fichiers et la décision attendue.
cd "$(dirname "$0")" || exit 1
fail=0
cas() { # cas <attendu> <fichiers...>
  local attendu=$1; shift
  local got
  got=$(printf '%s\n' "$@" | bash decider.sh)
  if [ "$got" != "$attendu" ]; then echo "ÉCHEC : attendu « $attendu », obtenu « $got » pour : $*"; fail=1; fi
}
cas oui crates/core/src/theme.rs
cas oui src-tauri/src/lib.rs
cas oui src-tauri/Cargo.lock
cas oui ui/src/main/main.ts
cas oui ui/package-lock.json
cas oui themes/nocturne/theme.json
cas oui transitions/tuiles/transition.webm
cas oui alertes/sub/alerte.webm
cas oui shaders/faisceau/corps.hlsli
cas oui transitions/faisceau/transition.json
cas oui crates/engine/src/shader_source.rs
cas oui Cargo.lock
cas oui Cargo.toml
cas oui docs/notes.md crates/app/src/update.rs
cas non docs/superpowers/specs/x.md
cas non orchestrator/STATE.md orchestrator/criteria.md
cas non tools/shaders/faisceau/page.mjs
cas non tools/themes/generer.mjs tools/release/decider.sh tools/alertes/generer.mjs
cas non README.md index.html banner.png
cas non .github/workflows/build.yml
cas non ui/tests/main.spec.ts ui/tests/unit-main.spec.ts
cas non LICENSE THIRD-PARTY-NOTICES.md
cas non "docs/dossier avec espace/crates/x.rs"
# Liste vide : rien n'a changé.
[ "$(printf '' | bash decider.sh)" = "non" ] || { echo "ÉCHEC : liste vide"; fail=1; }
[ "$fail" -eq 0 ] && echo "decider.sh : tous les cas passent"
exit "$fail"
