#!/usr/bin/env bash
# Valide les fichiers de l'orchestrateur. Affiche OK ou la liste des erreurs.
set -u
cd "$(dirname "$0")/.."
errors=0
fail() { echo "ERREUR: $1"; errors=$((errors + 1)); }

for a in builder tester reviewer design-critic verifier; do
  f=".claude/agents/$a.md"
  if [ ! -f "$f" ]; then fail "agent manquant: $f"; continue; fi
  fm=$(awk 'NR==1 && $0!="---"{exit} NR>1 && $0=="---"{exit} NR>1{print}' "$f")
  [ -n "$fm" ] || fail "$f: frontmatter absent"
  for k in name description tools; do
    printf '%s\n' "$fm" | grep -q "^$k:[[:space:]]*[^[:space:]]" || fail "$f: champ '$k' manquant dans le frontmatter"
  done
done

for f in ORCHESTRATOR.md criteria.md STATE.md DECISIONS.md human-gates.md run-checks.sh; do
  [ -f "orchestrator/$f" ] || fail "fichier manquant: orchestrator/$f"
done

if [ -f orchestrator/criteria.md ]; then
  ids=$(grep -E '^C[0-9]+[[:space:]]*\|' orchestrator/criteria.md | cut -d'|' -f1 | tr -d ' ')
  dup=$(printf '%s\n' "$ids" | sort | uniq -d)
  [ -z "$dup" ] || fail "identifiants de critères en double: $(echo $dup)"
  while IFS= read -r line; do
    cmd=$(printf '%s' "$line" | awk -F'|' '{print $3}' | tr -d '[:space:]')
    [ -n "$cmd" ] || fail "critère sans commande: $line"
  done < <(grep -E '^C[0-9]+[[:space:]]*\|' orchestrator/criteria.md)
fi

if [ "$errors" -eq 0 ]; then echo OK; else exit 1; fi
