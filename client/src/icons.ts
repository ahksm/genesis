// Значки погоды в SVG (без эмодзи): солнце, луна, облако, дождь, гроза, снег,
// туман, жара. Рисуются линиями в цвете текста, с одним цветным акцентом.

const NS = 'http://www.w3.org/2000/svg';

function svgEl(tag: string, attrs: Record<string, string | number>): SVGElement {
  const e = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
  return e;
}

const SUN = '#f5c242';
const MOON = '#d9e2f2';
const CLOUD = '#c9d2dc';
const DROP = '#6fb2ff';
const BOLT = '#f5c242';
const FLAKE = '#eef4ff';
const HEAT = '#ff9a4a';

function sun(g: SVGElement, cx: number, cy: number, r: number, colour = SUN): void {
  g.append(svgEl('circle', { cx, cy, r, fill: colour }));
  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * Math.PI * 2;
    const x1 = cx + Math.cos(a) * (r + 2.2);
    const y1 = cy + Math.sin(a) * (r + 2.2);
    const x2 = cx + Math.cos(a) * (r + 4.6);
    const y2 = cy + Math.sin(a) * (r + 4.6);
    g.append(svgEl('line', { x1, y1, x2, y2, stroke: colour, 'stroke-width': 1.8, 'stroke-linecap': 'round' }));
  }
}

function moon(g: SVGElement, cx: number, cy: number, r: number): void {
  // Серп: левая половина круга и более пологая дуга обратно.
  const d = `M${cx},${cy - r} A${r},${r} 0 0,0 ${cx},${cy + r} A${r * 1.3},${r * 1.3} 0 0,1 ${cx},${cy - r} Z`;
  g.append(svgEl('path', { d, fill: MOON, transform: `translate(${r * 0.35}, 0)` }));
}

function cloud(g: SVGElement, x: number, y: number, s: number, fill = CLOUD): void {
  const d =
    `M${x + 4 * s},${y + 12 * s} ` +
    `a${4 * s},${4 * s} 0 0,1 ${0.6 * s},${-7.9 * s} ` +
    `a${5.5 * s},${5.5 * s} 0 0,1 ${10.4 * s},${-1.6 * s} ` +
    `a${4.2 * s},${4.2 * s} 0 0,1 ${1.6 * s},${9.5 * s} Z`;
  g.append(svgEl('path', { d, fill, stroke: '#0e1216', 'stroke-width': 0.8, 'stroke-linejoin': 'round' }));
}

/** Значок погоды 28×28. kind — как в кадре; night — тёмное время суток. */
export function weatherIcon(kind: string, night: boolean, precipitating: boolean): SVGSVGElement {
  const svg = svgEl('svg', { viewBox: '0 0 28 28', width: 28, height: 28, 'aria-hidden': 'true', class: 'wx-svg' }) as SVGSVGElement;
  const g = svgEl('g', {});
  svg.append(g);
  const light = (cx: number, cy: number, r: number): void => (night ? moon(g, cx, cy, r) : sun(g, cx, cy, r));
  switch (kind) {
    case 'clear':
      light(14, 14, night ? 7 : 5.5);
      break;
    case 'heat':
      if (night) moon(g, 14, 11, 6);
      else sun(g, 14, 11, 5, HEAT);
      for (const x of [8, 14, 20]) {
        g.append(svgEl('path', { d: `M${x - 2},25 q2,-2 0,-4 q-2,-2 0,-4`, fill: 'none', stroke: HEAT, 'stroke-width': 1.5, 'stroke-linecap': 'round' }));
      }
      break;
    case 'cloudy':
      light(18, 9, night ? 5 : 4);
      cloud(g, 2, 9, 1.15);
      break;
    case 'fog':
      cloud(g, 3, 3, 1.05);
      for (const [y, x1, x2] of [
        [19, 4, 22],
        [23, 7, 25],
      ] as const) {
        g.append(svgEl('line', { x1, y1: y, x2, y2: y, stroke: CLOUD, 'stroke-width': 2, 'stroke-linecap': 'round' }));
      }
      break;
    case 'rain':
    case 'storm':
    case 'snow': {
      cloud(g, 2, 2, 1.15, kind === 'storm' ? '#9aa6b4' : CLOUD);
      if (!precipitating) break;
      if (kind === 'snow') {
        for (const [x, y] of [
          [8, 21],
          [14, 24],
          [20, 21],
        ] as const) {
          g.append(svgEl('circle', { cx: x, cy: y, r: 1.7, fill: FLAKE }));
        }
      } else {
        for (const x of [8, 14, 20]) {
          g.append(svgEl('line', { x1: x, y1: 18.5, x2: x - 2, y2: 24, stroke: DROP, 'stroke-width': 1.8, 'stroke-linecap': 'round' }));
        }
      }
      if (kind === 'storm') {
        g.append(svgEl('path', { d: 'M15,14 L11,21 L14.5,21 L12.5,27 L18.5,18.5 L15,18.5 L17,14 Z', fill: BOLT }));
      }
      break;
    }
    default:
      cloud(g, 2, 6, 1.15);
  }
  return svg;
}
