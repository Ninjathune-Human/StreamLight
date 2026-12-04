#!/usr/bin/env bash
# Lance la commande donnée (cargo test ...) et échoue si elle échoue ou si aucun test n'a réussi
# (une ligne « test result: ok. N passed » avec N >= 1). Évite qu'un binaire sans test passe pour vert.
set -u
out=$(mktemp)
trap 'rm -f "$out"' EXIT
"$@" >"$out" 2>&1 || { tail -n 30 "$out"; exit 1; }
if grep -Eq 'test result: ok\. [1-9][0-9]* passed' "$out"; then exit 0; fi
echo "aucun test n'a été exécuté : $*"
exit 1
