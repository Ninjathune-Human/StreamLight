// Le code QR vient du backend (SVG produit par crates/chat-server) mais est traité comme du balisage
// non fiable : il n'est jamais inséré dans la page. On l'analyse, on ne garde que des formes de dessin
// et des attributs de dessin, puis on le montre dans une balise <img> (data:), où un SVG ne peut ni
// exécuter de script ni charger de ressource.

const MAX_SVG_CHARS = 200_000;
const MAX_NODES = 20_000;

const ELEMENTS = new Set(['svg', 'g', 'path', 'rect', 'circle', 'polygon', 'polyline', 'line', 'title', 'desc']);
const ATTRIBUTES = new Set([
  'xmlns', 'version', 'width', 'height', 'viewBox', 'shape-rendering',
  'd', 'fill', 'fill-rule', 'x', 'y', 'cx', 'cy', 'r', 'rx', 'ry', 'x1', 'y1', 'x2', 'y2', 'points',
  'transform', 'stroke', 'stroke-width',
]);
/** Valeurs d'attribut qui pourraient charger ou exécuter quelque chose. */
const SUSPECT_VALUE = /url\s*\(|javascript:|data:|https?:|@import/i;

/** Rend un `data:image/svg+xml` sûr, ou `null` si le balisage n'est pas un SVG de dessin acceptable. */
export function safeSvgDataUrl(markup: unknown): string | null {
  if (typeof markup !== 'string' || markup.length === 0 || markup.length > MAX_SVG_CHARS) return null;
  // Pas de déclaration de type de document ni d'entités : rien à développer, rien à charger.
  if (/<!doctype|<!entity/i.test(markup)) return null;
  // Les attributs on* sont neutralisés avant l'analyse : le navigateur les ferait signaler par la CSP à la création
  // de l'élément. Ce n'est qu'une première couche ; le tri par liste blanche ci-dessous reste la règle.
  const text = markup.replace(/([\s/"'])on[a-z]+\s*=/gi, '$1data-retire=');
  const doc = new DOMParser().parseFromString(text, 'image/svg+xml');
  const root = doc.documentElement;
  if (!root || root.localName !== 'svg' || root.namespaceURI !== 'http://www.w3.org/2000/svg') return null;
  if (doc.getElementsByTagName('parsererror').length > 0) return null;

  let nodes = 0;
  let tooBig = false;
  const clean = (el: Element): void => {
    nodes += 1;
    if (nodes > MAX_NODES) {
      tooBig = true;
      return;
    }
    for (const a of [...el.attributes]) {
      const name = a.name;
      // `xmlns` seul est gardé ; les autres espaces de noms (xlink, xml, on*) sont retirés.
      if (!ATTRIBUTES.has(name) || SUSPECT_VALUE.test(a.value)) el.removeAttribute(name);
    }
    for (const child of [...el.children]) {
      if (!ELEMENTS.has(child.localName) || child.namespaceURI !== 'http://www.w3.org/2000/svg') child.remove();
      else clean(child);
      if (tooBig) return;
    }
    // Le texte libre (hors title et desc) n'a rien à faire dans un code QR.
    if (el.localName !== 'title' && el.localName !== 'desc') {
      for (const n of [...el.childNodes]) if (n.nodeType === Node.TEXT_NODE && n.textContent?.trim()) n.remove();
    }
  };
  clean(root);
  if (tooBig) return null;
  const xml = new XMLSerializer().serializeToString(root);
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(xml)}`;
}
