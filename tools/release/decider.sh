#!/usr/bin/env bash
# Publier ou non ? Lit sur l'entrée standard la liste des fichiers changés depuis le commit de la dernière version
# publiée (un chemin par ligne) et écrit « oui » si l'appli a changé, « non » sinon.
# L'appli : crates/, src-tauri/, ui/ hors tests, themes/, transitions/, alertes/, shaders/, fichiers Cargo et npm. Documentation, orchestrateur, outils,
# workflow et page de présentation seuls : pas de version.
set -u
while IFS= read -r f || [ -n "$f" ]; do
  f=${f%$'\r'}
  case "$f" in
    ui/tests/*) ;;
    crates/*|src-tauri/*|ui/*|themes/*|transitions/*|alertes/*|shaders/*|Cargo.toml|Cargo.lock) echo oui; exit 0 ;;
  esac
done
echo non
