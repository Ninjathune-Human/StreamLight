import { spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, existsSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { textesLibobs } from './compiler-comme-libobs.mjs';
const { ps } = textesLibobs();
const fxc = process.env.DRY ? '' : 'C:\\Program Files (x86)\\Windows Kits\\10\\bin\\10.0.26100.0\\x64\\fxc.exe';
const dossier = mkdtempSync(join(tmpdir(), 'bis-'));
const debut = ps.indexOf('float4 PSDraw');
const baseBrute = ps.slice(0, debut);
let base = baseBrute;
const stubs = {
  'ruban': ['float4 fz_ruban(', 'return float4(col, 0.0);'],
  'grains': ['float4 fz_grains(', 'return float4(0.0,0.0,0.0,0.0);'],
  'decor': ['float3 fz_decor(', 'return float3(0.2,0.2,0.2);'],
  'geantes': ['float4 fz_geantes(', 'return float4(0.0,0.0,0.0,0.0);'],
  'brume': ['float3 fz_brume(', 'return col;'],
  'pellicule': ['float3 fz_pellicule(', 'return col;'],
  'pos': ['float4 fz_pos(', 'return float4(0.0,0.0,0.0,1.0);'],
};
function stub(texte, noms) {
  for (const n of noms) {
    const [sig, corps] = stubs[n];
    const i = texte.indexOf(sig); const j = texte.indexOf('\n}\n', i);
    const accolade = texte.indexOf('{', i);
    texte = texte.slice(0, accolade + 1) + '\n' + corps + '\n' + texte.slice(j + 1);
  }
  return texte;
}
function tableaux(texte) {
  const rep = (sig, corps) => {
    const i = texte.indexOf(sig); const acc = texte.indexOf('{', i); const j = texte.indexOf('\n}\n', i);
    texte = texte.slice(0, acc + 1) + '\n' + corps + '\n' + texte.slice(j + 1);
  };
  rep('float4 fz_seg(float c, float i)', 'return fz_G[int(c) * 8 + int(i)];');
  rep('float fz_cour(float c, float i)', 'return fz_K[int(c) * 8 + int(i)].x;');
  rep('float fz_tot(float c)', 'return fz_T[int(c)].x;');
  return 'uniform float4 fz_G[32];\nuniform float4 fz_K[32];\nuniform float4 fz_T[4];\n' + texte;
}
const variantes = {}, ST = {};
variantes['PSDraw complet (tableaux)'] = 'float4 main(VertData v_in) : SV_Target { return PSDraw(v_in); }';
variantes['PSDraw complet (chaines)'] = variantes['PSDraw complet (tableaux)'];
variantes['PSDraw complet (branch)'] = variantes['PSDraw complet (tableaux)'];
variantes['PSDraw complet (flatten)'] = variantes['PSDraw complet (tableaux)'];
variantes['PSDraw complet (sansnoise)'] = variantes['PSDraw complet (tableaux)'];
variantes['volet'] = 'float4 main(VertData v_in) : SV_Target { return fz_volet(v_in.uv, float2(res_x,res_y), progress); }';
for (const [nom, main] of Object.entries(variantes)) {
  for (const opt of ['/O3']) {
    const f = join(dossier, 'v.hlsl');
    const complet = nom.startsWith('PSDraw'); let t = complet ? ps : baseBrute + '\n' + main + '\n'; if (nom.includes('tableaux')) t = tableaux(t);
    if (nom.includes('(branch)')) t = t.replace(/\bif \(/g, '[branch] if (');
    if (nom.includes('(flatten)')) t = t.replace(/\bif \(/g, '[flatten] if (');
    if (nom.includes('sansnoise')) t = t.replace(/float fz_hash\(float2 q\)\n\{[^}]*\}/, 'float fz_hash(float2 q)\n{\nreturn frac(q.x * 0.1031 + q.y * 0.7);\n}'); writeFileSync(f, t);
    const t0 = performance.now();
    const r = spawnSync(fxc, ['/nologo', '/T', 'ps_4_0', '/E', 'main', opt, '/Fc', join(dossier, 'v.asm'), f], { encoding: 'utf8', timeout: 120000 });
    const d = ((performance.now() - t0) / 1000).toFixed(2);
    let n = '?';
    try { n = readFileSync(join(dossier, 'v.asm'), 'latin1').match(/Approximately (\d+)/)?.[1] ?? '?'; } catch {}
    const msg = ((r.stdout || '') + (r.stderr || '')).split('\n').filter((l) => /error/.test(l)).slice(0, 2).join(' | ');
    console.log(`${nom} ${opt}: ${d}s code ${r.status ?? r.error?.code} instr ${n} ${msg}`);
  }
}
