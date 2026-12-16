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
const variantes = {
  'A rien (front-end seul)': 'float4 main(VertData v_in) : SV_Target { return float4(1.0,0.0,0.0,1.0); }',
  'B volet seul': 'float4 main(VertData v_in) : SV_Target { return fz_volet(v_in.uv, float2(res_x,res_y), progress); }',
  'C ecran mode 0': 'float4 main(VertData v_in) : SV_Target { return fz_ecran(v_in.uv, float2(res_x,res_y), 0.0, phase, tighten, sweep); }',
  'D ecran mode 1': 'float4 main(VertData v_in) : SV_Target { return fz_ecran(v_in.uv, float2(res_x,res_y), 1.0, phase, tighten, sweep); }',
  'E ecran mode 2': 'float4 main(VertData v_in) : SV_Target { return fz_ecran(v_in.uv, float2(res_x,res_y), 2.0, phase, tighten, sweep); }',
  'F proj seul': 'float4 main(VertData v_in) : SV_Target { float3 r = fz_proj(mode, v_in.uv*1000.0, 0.0, phase*100.0); return float4(r,1.0); }',
  'G ruban mode 0': 'float4 main(VertData v_in) : SV_Target { return fz_ruban(float3(0.1,0.1,0.1), v_in.uv*1000.0, 1.0, 0.0, phase, float4(0.0,1.0,0.0,1.0), float4(0.0,1.0,0.0,1.0)); }',
  'H pos seul': 'float4 main(VertData v_in) : SV_Target { return fz_pos(mode, phase*100.0); }',
  'I decor seul': 'float4 main(VertData v_in) : SV_Target { return float4(fz_decor(v_in.uv*1000.0, 1.0),1.0); }',
  'J geantes seul': 'float4 main(VertData v_in) : SV_Target { return fz_geantes(v_in.uv*1000.0, progress, 1.0, 1.0, 1.0); }',
  'K grains seul': 'float4 main(VertData v_in) : SV_Target { return fz_grains(v_in.uv*1000.0, phase, 20.0, 12.0, 12.0, 10.0, 30.0, 1.6, 0.28, 0.3, 11.0, 1.0, 1.0); }',
};
for (const [nom, main] of Object.entries(variantes)) {
  for (const opt of ['/O3']) {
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
