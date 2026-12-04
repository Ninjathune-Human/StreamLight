#!/usr/bin/env bash
# Exécute chaque critère de criteria.md, écrit le tableau dans STATE.md.
# Code de sortie non nul si au moins un critère échoue.
set -u
cd "$(dirname "$0")/.."
state=orchestrator/STATE.md
crit=orchestrator/criteria.md
total=0; failed=0
rows=""

while IFS= read -r line || [ -n "$line" ]; do
  line=${line%$'\r'}
  [[ "$line" =~ ^C[0-9]+\ \|\  ]] || continue
  IFS='|' read -r id desc cmd _ <<< "$line"
  trim() { local v="$1"; v="${v#"${v%%[![:space:]]*}"}"; printf '%s' "${v%"${v##*[![:space:]]}"}"; }
  id=$(trim "$id"); desc=$(trim "$desc"); cmd=$(trim "$cmd")
  total=$((total + 1))
  if [ -z "$cmd" ]; then status="ÉCHEC"; failed=$((failed + 1))
  elif bash -c "$cmd" </dev/null >/dev/null 2>&1; then status="réussi"
  else status="ÉCHEC"; failed=$((failed + 1)); fi
  rows="${rows}| ${id} | ${desc} | ${status} |"$'\n'
done < "$crit"
[ "$total" -ge 1 ] || { echo "aucun critère dans $crit"; exit 1; }

# Conserve la section « Tâches » existante (tout ce qui suit le marqueur).
tasks=""
if [ -f "$state" ] && grep -q '^## Tâches' "$state"; then
  tasks=$(sed -n '/^## Tâches/,$p' "$state")
else
  tasks=$'## Tâches\n\nAucune tâche suivie pour le moment.\nÉtats possibles : à faire, en cours, terminée, bloquée.'
fi

{
  echo "# État"
  echo
  echo "Généré par orchestrator/run-checks.sh le $(date -u +%Y-%m-%dT%H:%M:%SZ)."
  echo
  echo "## Critères"
  echo
  echo "Résultat : $((total - failed)) réussis sur ${total}."
  echo
  echo "| Id | Description | État |"
  echo "|---|---|---|"
  printf '%s' "$rows"
  echo
  printf '%s\n' "$tasks"
} > "$state.tmp" && mv "$state.tmp" "$state"

cat "$state" | sed -n '/^## Critères/,/^## Tâches/p' | head -n -1
[ "$failed" -eq 0 ]
