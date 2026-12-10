// Maquette des profils de stream : greffe le panneau sur l'application construite en mode simulé, puis capture.
// Usage : dans ui/, `node build-main.mjs --mock`, `MAIN_PORT=4399 node serve-main.mjs`, puis
// `EXE=<chemin de chromium> node ../docs/superpowers/specs/2026-12-10-profils-stream-maquette.mjs <dossier de sortie>`.
import { chromium } from '../../../ui/node_modules/@playwright/test/index.mjs';
const URL = 'http://127.0.0.1:4399/';
const out = (process.argv[2] ?? '.') + '/';
const CSS = `
#twitch-etat.mq-pilule { color: var(--text); font-weight: 600; font-size: .9375rem; }
@media (max-width: 640px) { #twitch-etat.mq-pilule { font-size: 0; } .titre { font-size: 1.125rem !important; } }
#twitch-menu.mq-pop { inline-size: min(24rem, calc(100vw - 24px)); padding: 16px 16px 10px; gap: 14px; --mq-rang: 36px; --mq-tag: 28px; }
@media (pointer: coarse) { #twitch-menu.mq-pop { --mq-rang: 44px; --mq-tag: 32px; } }
.mq-bloc { display: grid; gap: 6px; position: relative; }
.mq-rub { display: flex; justify-content: space-between; align-items: baseline; font: 600 .8125rem/1.2 var(--sans); font-stretch: 108%; color: var(--text-2); }
.mq-rub .mq-compte { font-weight: 400; font-stretch: 100%; }
.mq-liste { display: grid; gap: 2px; }
.mq-profil { display: grid; grid-template-columns: 16px minmax(0, 1fr) 32px 32px; align-items: center; gap: 10px; block-size: var(--mq-rang); padding: 0 2px 0 12px; border-radius: 10px; font-weight: 500; }
.mq-profil[aria-checked="true"] { background: var(--surface-2); box-shadow: inset 0 0 0 1px var(--line); font-weight: 600; }
.mq-radio { inline-size: 16px; block-size: 16px; border-radius: 50%; box-shadow: inset 0 0 0 1.5px #70767d; }
.mq-profil[aria-checked="true"] .mq-radio { box-shadow: inset 0 0 0 5px var(--accent); background: var(--on-accent); }
.mq-ico { inline-size: 32px; block-size: 32px; display: grid; place-items: center; color: var(--text-2); border-radius: 50%; }
.mq-ico[data-ouvert] { background: var(--surface); color: var(--text); }
.mq-ico svg, .mq-nouveau svg, .mq-tag svg, .mq-cat svg, .mq-rech svg { inline-size: 18px; block-size: 18px; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
.mq-nouveau { display: inline-flex; align-items: center; gap: 8px; block-size: var(--mq-rang); padding: 0 12px 0 11px; color: var(--text-2); font-size: .875rem; justify-self: start; }
.mq-sep { block-size: 1px; background: var(--line); margin-inline: -16px; }
.mq-titre { min-block-size: 64px; padding: 10px 14px; border-radius: 14px; background: var(--surface-2); box-shadow: inset 0 0 0 1px var(--line); line-height: 1.35; }
.mq-cat { display: grid; grid-template-columns: 30px minmax(0, 1fr) 18px; gap: 12px; align-items: center; block-size: 52px; padding: 0 12px 0 6px; border-radius: 14px; background: var(--surface-2); box-shadow: inset 0 0 0 1px var(--line); font-weight: 500; }
.mq-cat[data-ouvert] { box-shadow: inset 0 0 0 2px var(--focus); }
.mq-cat svg { color: var(--text-2); }
.mq-jaq { inline-size: 30px; block-size: 40px; border-radius: 4px; background: #3b3f6b; color: #cfd3ff; display: grid; place-items: center; font: 700 .6875rem/1 var(--sans); }
.mq-jaq[data-t="b"] { background: #5b4630; color: #f1d9b8; } .mq-jaq[data-t="c"] { background: #2f5148; color: #bfe9d9; } .mq-jaq[data-t="d"] { background: #4d3550; color: #ecc9f0; }
.mq-tags { display: flex; flex-wrap: wrap; gap: 6px; }
.mq-tag { display: inline-flex; align-items: center; gap: 4px; block-size: var(--mq-tag); padding: 0 6px 0 12px; border-radius: 999px; background: var(--surface-2); box-shadow: inset 0 0 0 1px var(--line); font-size: .8125rem; }
.mq-tag svg { inline-size: 14px; block-size: 14px; color: var(--text-2); }
.mq-tag-champ { display: inline-flex; align-items: center; block-size: var(--mq-tag); padding: 0 12px; border-radius: 999px; border: 1px dashed #5a5f66; font-size: .8125rem; color: var(--text-2); }
.mq-etat { display: flex; align-items: center; gap: 8px; font-size: .8125rem; color: var(--text-2); }
.mq-pied { display: flex; justify-content: space-between; align-items: center; min-block-size: 36px; font-size: .8125rem; color: var(--text-2); }
.mq-pied b { font-weight: 500; color: var(--text); }
.mq-menu { position: absolute; z-index: 30; display: grid; gap: 2px; padding: 6px; background: var(--surface); border-radius: 12px; box-shadow: 0 0 0 1px var(--line), 0 16px 40px rgba(0, 0, 0, .4); }
.mq-menu > div { display: flex; align-items: center; gap: 10px; block-size: var(--mq-rang); padding: 0 12px; border-radius: 8px; white-space: nowrap; }
.mq-menu > div[data-survol] { background: var(--surface-2); }
.mq-menu .mq-danger { color: var(--danger-texte); }
.mq-menu-actions { inset-inline-end: 2px; inset-block-start: calc(var(--mq-rang) + 26px); min-inline-size: 9rem; }
.mq-menu-cat { inset-inline: 0; inset-block-start: calc(100% + 6px); }
.mq-rech { display: grid; grid-template-columns: 18px 1fr; gap: 10px; align-items: center; block-size: 40px !important; padding: 0 12px; border-radius: 20px !important; background: var(--surface-2); box-shadow: inset 0 0 0 2px var(--focus); margin-block-end: 4px; }
.mq-rech svg { color: var(--text-2); }
.mq-menu-cat .mq-jaq { inline-size: 24px; block-size: 32px; font-size: .5625rem; }
.mq-menu-cat > div:not(.mq-rech) { block-size: 44px; }
`;
const I = {
  crayon: '<svg viewBox="0 0 20 20"><path d="M4 16l.8-3.2 8.7-8.7a1.5 1.5 0 0 1 2.1 0l.3.3a1.5 1.5 0 0 1 0 2.1L7.2 15.2 4 16z"/></svg>',
  points: '<svg viewBox="0 0 20 20"><path d="M5 10h.01M10 10h.01M15 10h.01" stroke-width="2.4"/></svg>',
  plus: '<svg viewBox="0 0 20 20"><path d="M10 4v12M4 10h12"/></svg>',
  croix: '<svg viewBox="0 0 20 20"><path d="M6 6l8 8M14 6l-8 8"/></svg>',
  encoche: '<svg viewBox="0 0 20 20"><path d="M5 8l5 5 5-5"/></svg>',
  loupe: '<svg viewBox="0 0 20 20"><circle cx="9" cy="9" r="5"/><path d="M13 13l4 4"/></svg>',
};
const tag = (t) => `<span class="mq-tag">${t}${I.croix}</span>`;
const HTML = (etat) => `
<div class="mq-bloc">
  <div class="mq-rub"><span>Profils</span></div>
  <div class="mq-liste" role="radiogroup">
    <div class="mq-profil" role="radio" aria-checked="true"><span class="mq-radio"></span><span>ARC Raiders</span><span class="mq-ico">${I.crayon}</span><span class="mq-ico" ${etat === 'actions' ? 'data-ouvert' : ''}>${I.points}</span></div>
    <div class="mq-profil" role="radio" aria-checked="false"><span class="mq-radio"></span><span>WoW</span></div>
    <div class="mq-profil" role="radio" aria-checked="false"><span class="mq-radio"></span><span>Just Chatting</span></div>
  </div>
  <div class="mq-nouveau">${I.plus}<span>Nouveau profil</span></div>
  ${etat === 'actions' ? '<div class="mq-menu mq-menu-actions"><div data-survol>Dupliquer</div><div class="mq-danger">Supprimer</div></div>' : ''}
</div>
<div class="mq-sep"></div>
<div class="mq-bloc">
  <div class="mq-rub"><span>Titre</span><span class="mq-compte">38 / 140</span></div>
  <div class="mq-titre">ARC Raiders : raids du soir en trio, jour 12</div>
</div>
<div class="mq-bloc">
  <div class="mq-rub"><span>Catégorie</span></div>
  <div class="mq-cat" ${etat === 'categorie' ? 'data-ouvert' : ''}><span class="mq-jaq">AR</span><span>ARC Raiders</span>${I.encoche}</div>
  ${etat === 'categorie' ? `<div class="mq-menu mq-menu-cat">
    <div class="mq-rech">${I.loupe}<span>world</span></div>
    <div data-survol><span class="mq-jaq" data-t="b">WW</span><span>World of Warcraft</span></div>
    <div><span class="mq-jaq" data-t="c">WT</span><span>World of Tanks</span></div>
    <div><span class="mq-jaq" data-t="d">WS</span><span>World of Warships</span></div>
    <div><span class="mq-jaq">WZ</span><span>World War Z</span></div>
  </div>` : ''}
</div>
<div class="mq-bloc">
  <div class="mq-rub"><span>Tags</span><span class="mq-compte">4 / 10</span></div>
  <div class="mq-tags">${tag('Français')}${tag('FPS')}${tag('Extraction')}${tag('Coop')}<span class="mq-tag-champ">Ajouter</span></div>
</div>
<div class="mq-etat"><span class="pastille"></span><span>Envoyé à Twitch à 20:42</span></div>
<div class="mq-sep"></div>
<div class="mq-pied"><span><b>Twitch connecté</b></span><span>Modifier l'identifiant</span></div>`;

async function poser(page, etat) {
  await page.evaluate(({ html }) => {
    const b = document.getElementById('twitch-etat');
    b.hidden = false; b.classList.add('mq-pilule'); b.setAttribute('aria-expanded', 'true');
    for (const n of [...b.childNodes]) if (n.nodeType === 3) n.textContent = 'ARC Raiders';
    const enc = b.querySelector('.encoche'); if (enc) enc.style.rotate = '180deg';
    const m = document.getElementById('twitch-menu');
    m.hidden = false; m.classList.add('mq-pop'); m.innerHTML = html;
    const t = m.querySelector('.mq-titre').textContent.length; m.querySelector('.mq-compte').textContent = t + ' / 140';
    const a = m.parentElement.getBoundingClientRect();
    if (innerWidth < 640) { m.style.insetInlineEnd = 'auto'; m.style.insetInlineStart = (12 - a.left) + 'px'; }
  }, { html: HTML(etat) });
}
async function ouvrir(ctx) {
  const page = await ctx.newPage();
  await page.goto(URL);
  await page.waitForSelector('#scenes .scene-btn');
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.addStyleTag({ content: CSS });
  return page;
}
const nav = await chromium.launch({ executablePath: process.env.EXE });
const pc = await nav.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, bypassCSP: true });
const p = await ouvrir(pc);
for (const etat of ['repos', 'actions', 'categorie']) {
  await poser(p, etat);
  await p.waitForTimeout(150);
  if (etat === 'repos') await p.screenshot({ path: out + 'pc-repos.png' });
  const box = await p.locator('#twitch-menu').boundingBox();
  const bas = etat === 'categorie' ? 70 : 12;
  await p.screenshot({ path: out + `pop-${etat}.png`, clip: { x: box.x - 14, y: 0, width: box.width + 28, height: Math.min(900, box.y + box.height + bas) } });
  console.log(etat, JSON.stringify(box));
}
const tel = await nav.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true, bypassCSP: true });
const t = await ouvrir(tel);
await poser(t, 'repos');
await t.waitForTimeout(150);
await t.screenshot({ path: out + 'iphone-repos.png' });
console.log('iphone', JSON.stringify(await t.locator('#twitch-menu').boundingBox()), JSON.stringify(await t.locator('#twitch-etat').boundingBox()));
await nav.close();
