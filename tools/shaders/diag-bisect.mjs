import { spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, existsSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { textesLibobs } from './compiler-comme-libobs.mjs';
const { ps } = textesLibobs();
const fxc = 'C:\\Program Files (x86)\\Windows Kits\\10\\bin\\10.0.26100.0\\x64\\fxc.exe';
const dossier = mkdtempSync(join(tmpdir(), 'bis-'));
const debut = ps.indexOf('float4 PSDraw');
const base = ps.slice(0, debut);
const V = 'float4(0.0,1.0,0.0,1.0)';
const variantes = {};
for (const c of ['0.0','1.0','2.0','3.0']) {
  variantes[`proj c=${c}`] = `float4 main(VertData v_in) : SV_Target { float3 r = fz_proj(${c}, v_in.uv*1000.0, 0.0, phase*100.0); return float4(r,1.0); }`;
  variantes[`pos c=${c}`] = `float4 main(VertData v_in) : SV_Target { return fz_pos(${c}, phase*100.0); }`;
  variantes[`couche c=${c} voies 0-3`] = `float4 main(VertData v_in) : SV_Target { return fz_couche(float3(0.1,0.1,0.1), v_in.uv*1000.0, 1.0, ${c}, 0.0, 3.0, 1.0, -1.0, 2.0, ${V}, ${V}, phase, 20.0, 58.0, 10.0, 16.0); }`;
  variantes[`couche c=${c} voie 0 seule`] = `float4 main(VertData v_in) : SV_Target { return fz_couche(float3(0.1,0.1,0.1), v_in.uv*1000.0, 1.0, ${c}, 0.0, 0.0, 0.0, -1.0, 2.0, ${V}, ${V}, phase, 20.0, 58.0, 10.0, 16.0); }`;
}
variantes['ruban mode 0'] = `float4 main(VertData v_in) : SV_Target { return fz_ruban(float3(0.1,0.1,0.1), v_in.uv*1000.0, 1.0, 0.0, phase, ${V}, ${V}); }`;
variantes['ruban mode 1'] = `float4 main(VertData v_in) : SV_Target { return fz_ruban(float3(0.1,0.1,0.1), v_in.uv*1000.0, 1.0, 1.0, phase, ${V}, ${V}); }`;

for (const [nom, main] of Object.entries(variantes)) {
  for (const opt of ['/O3', '/Od']) {
    const f = join(dossier, 'v.hlsl');
    writeFileSync(f, base + '\n' + main + '\n');
    const t0 = performance.now();
    const r = spawnSync(fxc, ['/nologo', '/T', 'ps_4_0', '/E', 'main', opt, '/Fc', join(dossier, 'v.asm'), f], { encoding: 'utf8', timeout: 120000 });
    const d = ((performance.now() - t0) / 1000).toFixed(2);
    let n = '?';
    try { n = readFileSync(join(dossier, 'v.asm'), 'latin1').match(/Approximately (\d+)/)?.[1] ?? '?'; } catch {}
    const msg = ((r.stdout || '') + (r.stderr || '')).split('\n').filter((l) => /error/.test(l)).slice(0, 2).join(' | ');
    console.log(`${nom} ${opt}: ${d}s code ${r.status ?? r.error?.code} instr ${n} ${msg}`);
  }
}
