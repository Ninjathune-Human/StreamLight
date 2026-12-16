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
const PSMAIN = (m) => `float4 main(VertData v_in) : SV_Target { return fz_ecran(v_in.uv, float2(res_x,res_y), ${m}, phase, tighten, sweep); }`;
const variantes = {};
const sets = { 'rien': [], '-ruban': ['ruban'], '-grains': ['grains'], '-decor': ['decor'], '-geantes': ['geantes'], '-brume': ['brume'], '-pellicule': ['pellicule'], '-pos': ['pos'], '-ruban-grains': ['ruban','grains'], 'tout sauf ruban': ['grains','decor','geantes','brume','pellicule','pos'], 'tout sauf grains': ['ruban','decor','geantes','brume','pellicule','pos'] };
const ST = {};
for (const m of ['0.0', '1.0']) for (const [k, v] of Object.entries(sets)) { variantes[`ecran m=${m} ${k}`] = PSMAIN(m); ST[`ecran m=${m} ${k}`] = v; }
variantes['PSDraw complet'] = 'float4 main(VertData v_in) : SV_Target { return PSDraw(v_in); }';
ST['PSDraw complet'] = [];
if (process.env.DRY) { writeFileSync('/tmp/dry.hlsl', stub(baseBrute, ['ruban','geantes'])); process.exit(0); }
for (const [nom, main] of Object.entries(variantes)) {
  for (const opt of ['/O3']) {
    const f = join(dossier, 'v.hlsl');
    writeFileSync(f, stub(baseBrute, ST[nom] || []) + '\n' + (nom === 'PSDraw complet' ? ps.slice(debut) : main) + '\n');
    const t0 = performance.now();
    const r = spawnSync(fxc, ['/nologo', '/T', 'ps_4_0', '/E', 'main', opt, '/Fc', join(dossier, 'v.asm'), f], { encoding: 'utf8', timeout: 120000 });
    const d = ((performance.now() - t0) / 1000).toFixed(2);
    let n = '?';
    try { n = readFileSync(join(dossier, 'v.asm'), 'latin1').match(/Approximately (\d+)/)?.[1] ?? '?'; } catch {}
    const msg = ((r.stdout || '') + (r.stderr || '')).split('\n').filter((l) => /error/.test(l)).slice(0, 2).join(' | ');
    console.log(`${nom} ${opt}: ${d}s code ${r.status ?? r.error?.code} instr ${n} ${msg}`);
  }
}
