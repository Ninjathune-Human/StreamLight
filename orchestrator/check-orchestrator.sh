#!/usr/bin/env bash
# Valide les fichiers de l'orchestrateur. Affiche OK ou la liste des erreurs.
set -u
cd "$(dirname "$0")/.."
errors=0
fail() { echo "ERREUR: $1"; errors=$((errors + 1)); }

for f in criteria.md STATE.md DECISIONS.md human-gates.md run-checks.sh; do
  [ -f "orchestrator/$f" ] || fail "fichier manquant: orchestrator/$f"
done

if [ -f orchestrator/criteria.md ]; then
  n=0; ids=""
  while IFS= read -r line || [ -n "$line" ]; do
    line=${line%$'\r'}
    case "$line" in ""|"#"*) continue ;; esac
    if [[ "$line" =~ ^[[:space:]]*$ ]]; then continue; fi
    if ! [[ "$line" =~ ^C[0-9]+\ \|\  ]]; then fail "ligne de critère invalide: $line"; continue; fi
    pipes=${line//[^|]/}
    if [ "${#pipes}" -ne 3 ]; then fail "un critère doit avoir exactement 4 champs: $line"; continue; fi
    id=$(printf '%s' "$line" | cut -d'|' -f1 | tr -d ' ')
    cmd=$(printf '%s' "$line" | cut -d'|' -f3 | tr -d '[:space:]')
    [ -n "$cmd" ] || fail "critère sans commande: $line"
    ids="$ids$id"$'\n'
    n=$((n + 1))
  done < orchestrator/criteria.md
  [ "$n" -ge 1 ] || fail "aucun critère dans criteria.md"
  dup=$(printf '%s' "$ids" | sort | uniq -d)
  [ -z "$dup" ] || fail "identifiants de critères en double: $(echo $dup)"
fi

if [ "$errors" -eq 0 ]; then echo OK; else exit 1; fi
