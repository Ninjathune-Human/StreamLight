// Faux moteur de texte du `mockApi` : dessine un texte dans un canevas du navigateur, avec les mêmes règles de mise en page
// que le moteur Rust (la largeur du cadre fixe les retours à la ligne, jamais la taille ; la hauteur suit le texte).
// Il sert aux tests et à l'aperçu de développement ; la vraie image vient de la commande `render_text` (crates/app/src/text_preview.rs).
import { TEXT_SIZE_MAX, TEXT_SIZE_MIN, type TextRender, type TextRenderRequest, type TextStyle } from './api';

const LINE_HEIGHT_RATIO = 1.2;
const DEFAULT_COLOR = '#f2efe9';
const DEFAULT_FONT = 'Segoe UI';
const CANVAS_HEIGHT = 1080;

export const MOCK_FONTS = ['Archivo', 'Segoe UI', 'Arial', 'Georgia', 'Courier New', 'Times New Roman'];

const ctx = (): CanvasRenderingContext2D => {
  const c = document.createElement('canvas');
  return c.getContext('2d')!;
};

function fontOf(style: TextStyle, size: number): string {
  const family = (style.font ?? DEFAULT_FONT).replace(/["\\]/g, '');
  return `${style.italic === true ? 'italic ' : ''}${style.bold === false ? 400 : 600} ${size}px "${family}", sans-serif`;
}

/** Coupe le texte en lignes d'au plus `width` pixels : retours saisis respectés, mot trop long coupé à la lettre. */
function wrap(c: CanvasRenderingContext2D, text: string, width: number): string[] {
  const lines: string[] = [];
  for (const para of text.split('\n')) {
    let line = '';
    for (const word of para.split(' ')) {
      const trial = line === '' ? word : `${line} ${word}`;
      if (c.measureText(trial).width <= width) {
        line = trial;
        continue;
      }
      if (line !== '') lines.push(line);
      line = '';
      let rest = word;
      while (c.measureText(rest).width > width && rest.length > 1) {
        let n = rest.length - 1;
        while (n > 1 && c.measureText(rest.slice(0, n)).width > width) n -= 1;
        lines.push(rest.slice(0, n));
        rest = rest.slice(n);
      }
      line = rest;
    }
    lines.push(line);
  }
  return lines;
}

/** Plus grande taille dont la ligne tient dans la hauteur du cadre et pour laquelle le texte tient sur une ligne : ce que l'ancien affichage montrait. */
function legacySize(c: CanvasRenderingContext2D, request: TextRenderRequest, width: number): number {
  const top = Math.max(TEXT_SIZE_MIN, Math.min(TEXT_SIZE_MAX, Math.floor((request.h * CANVAS_HEIGHT) / LINE_HEIGHT_RATIO)));
  for (let size = top; size > TEXT_SIZE_MIN; size -= 1) {
    c.font = fontOf(request.style, size);
    if (request.text.split('\n').length === 1 && c.measureText(request.text).width <= width) return size;
  }
  return TEXT_SIZE_MIN;
}

export function mockRenderText(request: TextRenderRequest, canvasWidth: number): TextRender {
  const width = Math.max(1, Math.round(request.w * canvasWidth));
  const c = ctx();
  const style = request.style;
  const size = style.size !== undefined ? Math.min(TEXT_SIZE_MAX, Math.max(TEXT_SIZE_MIN, Math.round(style.size))) : legacySize(c, request, width);
  c.font = fontOf(style, size);
  const lines = wrap(c, request.text, width);
  const lineHeight = Math.round(size * LINE_HEIGHT_RATIO);
  const height = Math.max(1, lines.length) * lineHeight;
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const g = canvas.getContext('2d')!;
  g.font = fontOf(style, size);
  g.textBaseline = 'middle';
  const color = style.color ?? DEFAULT_COLOR;
  g.fillStyle = color;
  const align = style.align ?? 'center';
  g.textAlign = align;
  const x = align === 'left' ? 0 : align === 'right' ? width : width / 2;
  lines.forEach((line, i) => {
    const y = i * lineHeight + lineHeight / 2;
    g.fillText(line, x, y);
    if (style.underline === true) {
      const w = g.measureText(line).width;
      const x0 = align === 'left' ? 0 : align === 'right' ? width - w : (width - w) / 2;
      g.fillRect(x0, y + size * 0.4, w, Math.max(1, size / 14));
    }
  });
  return { png: canvas.toDataURL('image/png').split(',')[1]!, width, height, lines: lines.length, lineHeight, size, color };
}
