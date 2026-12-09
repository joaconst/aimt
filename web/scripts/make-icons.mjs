#!/usr/bin/env node
/**
 * Genera el set de iconos de AIMT (favicon.ico, apple-touch-icon e iconos PWA)
 * a partir de la misma geometría de 32 unidades que usa public/favicon.svg y la
 * marca inline del menú. Sin dependencias: PNG e ICO se codifican a mano.
 *
 *   node scripts/make-icons.mjs
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = join(ROOT, "public");

const BG = [0x0b, 0x0b, 0x0b];
const INK = [0xf1, 0xed, 0xe4];
const ACCENT = [0xff, 0x46, 0x55];

/* ---------------------------------------------- geometría (grilla 32×32) */

/** Patas de la "A": dos diagonales gruesas con remates perpendiculares. */
const LEG_LEFT = [
  [14.5225, 10.1597],
  [5.4225, 26.1597],
  [8.4225, 27.8403],
  [17.4775, 11.8403],
];
const LEG_RIGHT = [
  [17.4775, 10.1597],
  [26.5775, 26.1597],
  [23.5775, 27.8403],
  [14.5225, 11.8403],
];
/** Tapa la muesca del vértice: deja un tope plano bajo el rombo. */
const APEX = [
  [14.5225, 10.1597],
  [17.4775, 10.1597],
  [16, 11],
];
/** Travesaño horizontal. */
const BAR = [
  [10, 21],
  [22, 21],
  [22, 23.2],
  [10, 23.2],
];
/** Punto de mira: rombo de acento apoyado en el vértice. */
const DIAMOND = [
  [16, 4.5],
  [18.9, 7.4],
  [16, 10.3],
  [13.1, 7.4],
];

const INK_SHAPES = [LEG_LEFT, LEG_RIGHT, APEX, BAR];
const BADGE_RADIUS = 7;

/* ------------------------------------------------------------ rasterizado */

function insidePolygon(poly, x, y) {
  let hit = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i];
    const [xj, yj] = poly[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) {
      hit = !hit;
    }
  }
  return hit;
}

function insideBadge(x, y, radius) {
  const size = 32;
  if (x < 0 || y < 0 || x > size || y > size) return false;
  if (radius <= 0) return true;
  const cx = Math.min(Math.max(x, radius), size - radius);
  const cy = Math.min(Math.max(y, radius), size - radius);
  const dx = x - cx;
  const dy = y - cy;
  return dx * dx + dy * dy <= radius * radius;
}

/** Renderiza el badge a `size` px con supersampling para antialias. */
function render(size, { radius = BADGE_RADIUS, supersample } = {}) {
  const ss = supersample ?? (size <= 32 ? 8 : size <= 96 ? 6 : 4);
  const scale = 32 / size;
  const data = Buffer.alloc(size * size * 4);
  const total = ss * ss;

  for (let py = 0; py < size; py += 1) {
    for (let px = 0; px < size; px += 1) {
      let r = 0;
      let g = 0;
      let b = 0;
      let covered = 0;

      for (let sy = 0; sy < ss; sy += 1) {
        for (let sx = 0; sx < ss; sx += 1) {
          const ux = (px + (sx + 0.5) / ss) * scale;
          const uy = (py + (sy + 0.5) / ss) * scale;
          if (!insideBadge(ux, uy, radius)) continue;

          let color = BG;
          for (const poly of INK_SHAPES) {
            if (insidePolygon(poly, ux, uy)) {
              color = INK;
              break;
            }
          }
          if (insidePolygon(DIAMOND, ux, uy)) color = ACCENT;

          r += color[0];
          g += color[1];
          b += color[2];
          covered += 1;
        }
      }

      const i = (py * size + px) * 4;
      if (covered === 0) continue;
      // Cada muestra cubierta es opaca: promedio directo + alfa por cobertura.
      data[i] = Math.round(r / covered);
      data[i + 1] = Math.round(g / covered);
      data[i + 2] = Math.round(b / covered);
      data[i + 3] = Math.round((covered / total) * 255);
    }
  }

  return data;
}

/* ------------------------------------------------------------------- PNG */

const CRC_TABLE = (() => {
  const table = new Int32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c;
  }
  return table;
})();

function crc32(buf) {
  let c = -1;
  for (let i = 0; i < buf.length; i += 1) {
    c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ -1) >>> 0;
}

function pngChunk(type, data) {
  const out = Buffer.alloc(12 + data.length);
  out.writeUInt32BE(data.length, 0);
  out.write(type, 4, "ascii");
  data.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, 8 + data.length)), 8 + data.length);
  return out;
}

function encodePNG(size, rgba) {
  const rowBytes = size * 4 + 1;
  const raw = Buffer.alloc(rowBytes * size);
  for (let y = 0; y < size; y += 1) {
    raw[y * rowBytes] = 0; // filtro None
    rgba.copy(raw, y * rowBytes + 1, y * size * 4, (y + 1) * size * 4);
  }

  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  // compresión, filtro e interlace quedan en 0

  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    pngChunk("IHDR", ihdr),
    pngChunk("IDAT", deflateSync(raw, { level: 9 })),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

/* ------------------------------------------------------------------- ICO */

function encodeICO(entries) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2); // 1 = icono
  header.writeUInt16LE(entries.length, 4);

  const dir = Buffer.alloc(16 * entries.length);
  let offset = 6 + 16 * entries.length;

  entries.forEach((entry, index) => {
    const o = index * 16;
    const dim = entry.size >= 256 ? 0 : entry.size;
    dir[o] = dim;
    dir[o + 1] = dim;
    dir[o + 2] = 0; // paleta
    dir[o + 3] = 0; // reservado
    dir.writeUInt16LE(1, o + 4); // planos
    dir.writeUInt16LE(32, o + 6); // bits por píxel
    dir.writeUInt32LE(entry.png.length, o + 8);
    dir.writeUInt32LE(offset, o + 12);
    offset += entry.png.length;
  });

  return Buffer.concat([header, dir, ...entries.map((entry) => entry.png)]);
}

/* ------------------------------------------------------------------ main */

mkdirSync(OUT, { recursive: true });

const favicon = [16, 32, 48].map((size) => ({
  size,
  png: encodePNG(size, render(size)),
}));

const files = {
  "favicon.ico": encodeICO(favicon),
  // iOS recorta las esquinas por su cuenta: fondo a sangre, sin alfa.
  "apple-touch-icon.png": encodePNG(180, render(180, { radius: 0, supersample: 4 })),
  "icon-192.png": encodePNG(192, render(192)),
  "icon-512.png": encodePNG(512, render(512, { supersample: 3 })),
};

for (const [name, data] of Object.entries(files)) {
  writeFileSync(join(OUT, name), data);
  console.log(`  ${name.padEnd(22)} ${String(data.length).padStart(7)} bytes`);
}

console.log("Listo: iconos generados en web/public/");
