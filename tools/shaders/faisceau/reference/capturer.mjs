// Capture des images de référence : node capturer.mjs <dossier> [t1,t2,...] (secondes du film ; sans liste, tout le film à 30 images/s).
import { lancer } from '../../navigateur.mjs';
import { writeFileSync, mkdirSync } from 'node:fs';
const [outDir, times] = process.argv.slice(2);
mkdirSync(outDir, { recursive: true });
const { navigateur: browser, p: page } = await lancer(1280, 720);
page.on('console', (m) => console.log('console:', m.text()));
page.on('pageerror', (e) => console.log('erreur:', e.message));
await page.goto(new URL('./reference.html', import.meta.url).href);
await page.evaluate(() => document.fonts.ready.then(() => Promise.all(['120px Titre', '700 30px Tech', '800 60px Mono'].map((f) => document.fonts.load(f)))));
const duree = await page.evaluate(() => window.DUREE);
const fps = 30;
const liste = times ? times.split(',').map(Number) : Array.from({ length: Math.round(duree * fps) }, (_, i) => i / fps);
let n = 0;
for (const t of liste) {
  const data = await page.evaluate(([t, f]) => { window.film(t, f); return document.getElementById('c').toDataURL('image/jpeg', 0.92); }, [t, Math.round(t * fps)]);
  writeFileSync(`${outDir}/f${String(n++).padStart(5, '0')}.jpg`, Buffer.from(data.split(',')[1], 'base64'));
}
console.log('images', n, 'duree', duree);
await browser.close();
