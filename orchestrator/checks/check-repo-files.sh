#!/usr/bin/env bash
# Critère C21 : fichiers du dépôt (vitrine, enveloppe Tauri, workflow). Statique : ne compile rien.
set -u
cd "$(dirname "$0")/../.."
errors=0
fail() { echo "ERREUR: $1"; errors=$((errors + 1)); }

for f in index.html banner.png README.md tools/make-banner.mjs src-tauri/Cargo.toml src-tauri/tauri.conf.json \
  src-tauri/capabilities/main.json .github/workflows/build.yml; do
  [ -f "$f" ] || fail "fichier manquant: $f"
done

# banner.png : PNG de 1280 x 320
if [ -f banner.png ]; then
  sig=$(head -c 8 banner.png | od -An -tx1 | tr -d ' \n')
  [ "$sig" = "89504e470d0a1a0a" ] || fail "banner.png n'est pas un PNG"
  w=$(od -An -tu1 -j16 -N4 banner.png | awk '{print $1*16777216+$2*65536+$3*256+$4}')
  h=$(od -An -tu1 -j20 -N4 banner.png | awk '{print $1*16777216+$2*65536+$3*256+$4}')
  [ "$w" = 1280 ] && [ "$h" = 320 ] || fail "banner.png fait ${w}x${h}, attendu 1280x320"
fi

# README : la banderole est la première ligne, en français
[ "$(head -n 1 README.md 2>/dev/null)" = '![StreamLight](banner.png)' ] || fail "README.md doit commencer par la banderole"
grep -q 'banner.png' index.html 2>/dev/null || fail "index.html ne référence pas banner.png"
grep -q '<html lang="fr">' index.html 2>/dev/null || fail "index.html doit déclarer lang=fr"

# Cargo de l'enveloppe
if [ -f src-tauri/Cargo.toml ]; then
  grep -q '^\[workspace\]' src-tauri/Cargo.toml || fail "src-tauri/Cargo.toml: table [workspace] vide absente"
  grep -q '^license = "MIT"' src-tauri/Cargo.toml || fail "src-tauri/Cargo.toml: licence MIT attendue"
  grep -q '^publish = false' src-tauri/Cargo.toml || fail "src-tauri/Cargo.toml: publish = false attendu"
fi

# Configuration Tauri : JSON valide, valeurs imposées, CSP identique à celle de la fenêtre
if [ -f src-tauri/tauri.conf.json ] && [ -f ui/src/main/index.html ]; then
  python3 - <<'PY' || errors=$((errors + 1))
import json, re, sys
c = json.load(open('src-tauri/tauri.conf.json'))
bad = []
if c['build']['frontendDist'] != '../ui/dist/main': bad.append('frontendDist')
bc = c['build'].get('beforeBuildCommand')
if not (isinstance(bc, dict) and bc.get('script') == 'npm run build:main'): bad.append('beforeBuildCommand')
# cwd relatif a src-tauri (le CLI s'y place avant de lancer le hook) : ui/ est donc ../ui
if not (isinstance(bc, dict) and bc.get('cwd') == '../ui'): bad.append('beforeBuildCommand.cwd doit valoir ../ui')
if c['app'].get('withGlobalTauri') is not True: bad.append('withGlobalTauri')
if c['app']['windows'][0]['title'] != 'StreamLight': bad.append('titre de la fenêtre')
csp = c['app']['security'].get('csp')
if not isinstance(csp, str) or not csp: bad.append('csp absente')
else:
    html = open('ui/src/main/index.html', encoding='utf-8').read()
    m = re.search(r'Content-Security-Policy"\s+content="([^"]*)"', html)
    if not m or m.group(1) != csp: bad.append('csp differente de celle de ui/src/main/index.html')
    if re.search(r'https?://', csp.replace('http://ipc.localhost', '')): bad.append('csp avec origine distante')
    if 'unsafe' in csp: bad.append('csp avec unsafe')
cap = json.load(open('src-tauri/capabilities/main.json'))
perms = [p if isinstance(p, str) else p['identifier'] for p in cap['permissions']]
if sorted(perms) != ['core:event:allow-listen', 'core:event:allow-unlisten', 'core:path:allow-resolve-directory', 'dialog:allow-open', 'drag:default', 'opener:allow-open-url']: bad.append('permissions de la capacite: %r' % perms)
for b in bad: print('ERREUR: tauri.conf.json / capacite : ' + b)
sys.exit(1 if bad else 0)
PY
fi

# Workflow : permissions minimales, actions officielles, tag après déploiement
wf=.github/workflows/build.yml
if [ -f "$wf" ]; then
  python3 - <<'PY' || errors=$((errors + 1))
import sys, yaml
w = yaml.safe_load(open('.github/workflows/build.yml'))
bad = []
if w.get('permissions') != {'contents': 'read'}: bad.append('permissions de niveau workflow: contents: read seul')
if 'concurrency' not in w: bad.append('concurrency absente')
jobs = w['jobs']
for j in ('linux', 'windows', 'site', 'deploy', 'tag'):
    if j not in jobs: bad.append('job manquant: ' + j)
if 'windows-latest' not in str(jobs.get('windows', {}).get('runs-on')): bad.append('job windows sans windows-latest')
if jobs.get('deploy', {}).get('permissions') != {'pages': 'write', 'id-token': 'write'}: bad.append('permissions de deploy')
if jobs.get('tag', {}).get('permissions') != {'contents': 'write'}: bad.append('permissions de tag')
if 'deploy' not in jobs.get('tag', {}).get('needs', []) and jobs.get('tag', {}).get('needs') != 'deploy': bad.append('tag doit dépendre de deploy')
default = "github.ref == format('refs/heads/{0}', github.event.repository.default_branch)"
if default not in str(jobs.get('site', {}).get('if')): bad.append('site: condition de branche par defaut absente')
tag_if = str(jobs.get('tag', {}).get('if'))
if "needs.deploy.result == 'success'" not in tag_if: bad.append("tag: if doit contenir needs.deploy.result == 'success'")
if default not in tag_if: bad.append('tag: condition de branche par defaut absente')
if jobs.get('site', {}).get('needs') != ['linux']: bad.append('site ne doit attendre que linux')
import re
for name, job in jobs.items():
    for s in job.get('steps', []):
        u = s.get('uses', '')
        if u and not u.startswith('actions/'):
            if not re.search(r'@v?\d', u) and not re.search(r'@[0-9a-f]{40}$', u): bad.append('action tierce non epinglee: ' + u)
        elif u and '@' not in u: bad.append('action sans version: ' + u)
for b in bad: print('ERREUR: build.yml : ' + b)
sys.exit(1 if bad else 0)
PY
fi

# Licence du projet : MIT (porte 5, décision de l'utilisateur du 2026-12-15), texte dans LICENSE
head -n 1 LICENSE 2>/dev/null | grep -q '^MIT License' || fail "LICENSE absent ou ne commence pas par MIT License"
for f in Cargo.toml crates/*/Cargo.toml src-tauri/Cargo.toml; do
  if grep -q '^license' "$f"; then
    grep -Eq '^license(\.workspace = true| = "MIT")$' "$f" || fail "$f : licence MIT attendue"
  fi
done
grep -q '^license = "MIT"' Cargo.toml || fail "Cargo.toml racine : licence MIT attendue"
grep -q '"license": "MIT"' ui/package.json || fail "ui/package.json : licence MIT attendue"

# Installateur : binaires OBS embarqués, vérifiés dans le journal, et essais Windows bloquants
if grep -q 'continue-on-error' .github/workflows/build.yml; then
  python3 - <<'PY' || errors=$((errors + 1))
import re, sys
t = open('.github/workflows/build.yml', encoding='utf-8').read()
# seul l'essai de démarrage de l'application installée peut ne pas bloquer
steps = re.split(r'\n      - ', t)
bad = [s.splitlines()[0] for s in steps if 'continue-on-error' in s and 'Essai de démarrage' not in s.splitlines()[0]]
for b in bad: print('ERREUR: étape non bloquante : ' + b)
sys.exit(1 if bad else 0)
PY
fi
python3 - <<'PY' || errors=$((errors + 1))
import re, sys
t = open('.github/workflows/build.yml', encoding='utf-8').read()
i = t.index('\n  bundle:\n    name')
j = t.index('\n  site:', i)
b = t[i:j]
bad = []
for need in ('cargo obs-build build --out-dir obs-runtime', 'obs-runtime/obs.dll', 'Get-ChildItem src-tauri/obs-runtime', '"obs-runtime": ""', '--config obs-resources.conf.json', '/S', 'obs.dll'):
    if need not in b: bad.append('job bundle sans ' + need)
if 'exit 1' not in b: bad.append('job bundle sans échec explicite')
for k in bad: print('ERREUR: workflow : ' + k)
sys.exit(1 if bad else 0)
PY

# Code unsafe du moteur : isolé dans trois modules, celui de l'aperçu, la source native des shaders (exception approuvée
# par l'utilisateur le 2026-12-16 pour le thème Faisceau) et les compteurs d'images (approuvée le 2026-12-24), voir orchestrator/DECISIONS.md
unsafe_files=$(grep -rl 'unsafe' crates/engine/src crates/app/src 2>/dev/null | sort | tr '\n' ' ')
[ "$unsafe_files" = "crates/engine/src/obs_stats.rs crates/engine/src/preview_gpu.rs crates/engine/src/shader_source.rs " ] || fail "unsafe hors de obs_stats.rs, preview_gpu.rs et shader_source.rs : $unsafe_files"

# Thème et transition Faisceau (shader) : fichiers livrés, et ressources de l'installateur qui les embarquent
for f in shaders/faisceau/faisceau.effect shaders/faisceau/corps.hlsli themes/faisceau/theme.json themes/faisceau/starting.jpg \
  themes/faisceau/pause.jpg themes/faisceau/ending.jpg transitions/faisceau/transition.json transitions/faisceau/poster.png \
  tools/shaders/faisceau/reference/reference.html tools/shaders/faisceau/reference/capturer.mjs tools/shaders/comparaison.mjs; do
  [ -f "$f" ] || fail "fichier du thème Faisceau manquant: $f"
done
for r in '"../shaders": "shaders"' '"../themes/faisceau": "themes/faisceau"' '"../transitions/faisceau": "transitions/faisceau"'; do
  grep -qF "$r" src-tauri/tauri.conf.json || fail "tauri.conf.json: ressource absente: $r"
  grep -qF "$r" .github/workflows/build.yml || fail "build.yml: ressource de l'installateur absente: $r"
done

# Règles de style : ni tiret cadratin ni emoji dans les fichiers de la vitrine et de l'enveloppe
python3 - <<'PY' || errors=$((errors + 1))
import pathlib, re, sys
files = [pathlib.Path(x) for x in ('README.md', 'index.html', 'tools/make-banner.mjs', '.github/workflows/build.yml')]
for p in pathlib.Path('src-tauri').rglob('*'):
    if p.is_file() and p.suffix in ('.rs', '.toml', '.json') and 'target' not in p.parts and 'gen' not in p.parts:
        files.append(p)
emoji = re.compile('[\U0001F300-\U0001FAFF\u2600-\u27BF]')
bad = 0
for f in files:
    if not f.is_file():
        continue
    t = f.read_text(encoding='utf-8')
    if '\u2014' in t:
        print('ERREUR: tiret cadratin dans', f); bad += 1
    if emoji.search(t):
        print('ERREUR: emoji dans', f); bad += 1
sys.exit(1 if bad else 0)
PY

if [ "$errors" -eq 0 ]; then echo "fichiers du dépôt conformes"; else exit 1; fi
