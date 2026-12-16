// Compile l'effet Faisceau exactement comme libobs 32.1.2 sous Windows, et mesure la duree.
//
// Ce que fait libobs (releve dans OBS Studio 32.1.2) :
//  - libobs/graphics/effect-parser.c (ep_makeshaderstring, ep_write_main) : pour chaque passe de la technique, il
//    ecrit les uniformes utilises, les structures, les fonctions appelees (dans l'ordre des dependances), puis une
//    fonction `main` qui appelle le programme nomme par la passe (vertex_shader / pixel_shader) ;
//  - libobs-d3d11/d3d11-shaderprocessor.cpp (BuildString) : prefixe `static const bool obs_glsl_compile = false;`,
//    remplace les jetons POSITION par SV_Position et TARGET par SV_Target ;
//  - libobs-d3d11/d3d11-shader.cpp : D3DCompile(texte, ..., "main", "vs_4_0" ou "ps_4_0",
//    D3D10_SHADER_OPTIMIZATION_LEVEL3, 0, ...) : modele de shader 4.0, optimisation maximale (/O3 pour fxc), aucun
//    autre drapeau (flags2 = 0). fxc.exe du SDK Windows appelle le meme D3DCompile avec les memes drapeaux.
//
// Usage : node tools/shaders/compiler-comme-libobs.mjs [--max-s 3] [--timeout-s 600] [--ecrire dossier]
//   --ecrire dossier : n'ecrit que les deux textes HLSL (ps.hlsl, vs.hlsl), sans compiler (utile sous Linux).
// Sortie : duree et nombre d'instructions de chaque shader ; code 1 si la compilation echoue ou depasse --max-s.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { effetComplet } from './faisceau/page.mjs';

const PREFIXE = 'static const bool obs_glsl_compile = false;\n\n';

function remplacerJetons(texte) {
  return texte.replace(/\bPOSITION\b/g, 'SV_Position').replace(/\bTARGET\b/g, 'SV_Target');
}

/** Textes HLSL du vertex shader et du pixel shader, comme les construit libobs pour la technique Draw. */
export function textesLibobs(texte = effetComplet()) {
  const effet = texte.replace(/\r\n/g, '\n'); // extraction Windows en CRLF
  const technique = effet.match(/technique\s+Draw\s*\{[\s\S]*\}\s*$/);
  if (!technique) throw new Error('technique Draw introuvable');
  const vs = technique[0].match(/vertex_shader\s*=\s*(\w+)\(v_in\)/)[1];
  const ps = technique[0].match(/pixel_shader\s*=\s*(\w+)\(v_in\)/)[1];
  let reste = effet.slice(0, technique.index);
  const uniformes = [...reste.matchAll(/^uniform [^;]+;\s*$/gm)].map((m) => m[0].trim());
  reste = reste.replace(/^uniform [^;]+;\s*$/gm, '');
  const struct = reste.match(/struct\s+VertData\s*\{[\s\S]*?\};/)[0];
  reste = reste.replace(struct, '');
  const bloc = new RegExp(`VertData\\s+${vs}\\s*\\([^)]*\\)\\s*\\{[\\s\\S]*?\\n\\}\\n`);
  const fonctionVs = reste.match(bloc)[0];
  const fonctionsPs = reste.replace(fonctionVs, '');
  const uni = (garde) => uniformes.filter(garde).join('\n') + '\n\n';
  const texteVs = PREFIXE + uni((u) => u.includes('ViewProj')) + struct + '\n\n' + fonctionVs +
    `\nVertData main(VertData v_in)\n{\n\treturn ${vs}(v_in);\n}\n`;
  const textePs = PREFIXE + uni((u) => !u.includes('ViewProj')) + struct + '\n\n' + fonctionsPs +
    `\nfloat4 main(VertData v_in) : TARGET\n{\n\treturn ${ps}(v_in);\n}\n`;
  return { vs: remplacerJetons(texteVs), ps: remplacerJetons(textePs) };
}

function trouverFxc() {
  const racines = [process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)', process.env.ProgramFiles || 'C:\\Program Files'];
  const trouves = [];
  for (const r of racines) {
    const bin = join(r, 'Windows Kits', '10', 'bin');
    if (!existsSync(bin)) continue;
    for (const v of readdirSync(bin)) {
      const exe = join(bin, v, 'x64', 'fxc.exe');
      if (existsSync(exe)) trouves.push({ v, exe });
    }
  }
  trouves.sort((a, b) => a.v.localeCompare(b.v, undefined, { numeric: true }));
  return trouves.length ? trouves[trouves.length - 1] : null;
}

function option(nom, defaut) {
  const i = process.argv.indexOf(nom);
  return i >= 0 ? process.argv[i + 1] : defaut;
}

if (import.meta.url === `file://${process.argv[1]}` || process.argv[1]?.endsWith('compiler-comme-libobs.mjs')) {
  const maxS = Number(option('--max-s', '3'));
  const timeoutS = Number(option('--timeout-s', '600'));
  const textes = textesLibobs();
  const dossierEcrire = option('--ecrire', null);
  const dossier = dossierEcrire || mkdtempSync(join(tmpdir(), 'faisceau-hlsl-'));
  mkdirSync(dossier, { recursive: true });
  writeFileSync(join(dossier, 'vs.hlsl'), textes.vs);
  writeFileSync(join(dossier, 'ps.hlsl'), textes.ps);
  console.log(`textes HLSL ecrits dans ${dossier} (ps ${textes.ps.split('\n').length} lignes, vs ${textes.vs.split('\n').length} lignes)`);
  if (dossierEcrire) process.exit(0);
  const fxc = trouverFxc();
  if (!fxc) {
    console.error('fxc.exe introuvable (SDK Windows absent)');
    process.exit(2);
  }
  console.log(`fxc : ${fxc.exe} (SDK ${fxc.v})`);
  let echec = false;
  for (const [nom, cible] of [['vs', 'vs_4_0'], ['ps', 'ps_4_0']]) {
    const fichier = join(dossier, `${nom}.hlsl`);
    const asm = join(dossier, `${nom}.asm`);
    const t0 = performance.now();
    const r = spawnSync(fxc.exe, ['/nologo', '/T', cible, '/E', 'main', '/O3', '/Fc', asm, fichier], {
      encoding: 'utf8', timeout: timeoutS * 1000, maxBuffer: 64 * 1024 * 1024,
    });
    const duree = (performance.now() - t0) / 1000;
    let instr = '?';
    if (existsSync(asm)) {
      const m = readFileSync(asm, 'latin1').match(/Approximately (\d+) instruction slots used/);
      if (m) instr = m[1];
    }
    const sortie = `${r.stdout || ''}${r.stderr || ''}`.trim();
    const abandon = r.error && r.error.code === 'ETIMEDOUT';
    console.log(`${nom} (${cible}, /O3) : ${duree.toFixed(2)} s, ${instr} instructions, code ${abandon ? 'abandon apres ' + timeoutS + ' s' : r.status}`);
    if (sortie) console.log(sortie.split('\n').slice(0, 30).join('\n'));
    if (abandon || r.status !== 0) { echec = true; console.error(`${nom} : la compilation echoue`); }
    else if (duree > maxS) { echec = true; console.error(`${nom} : compilation trop longue (${duree.toFixed(2)} s > ${maxS} s)`); }
  }
  process.exit(echec ? 1 : 0);
}
