// Складывает все рисунки сцены (атлас и плитки земли) в PNG, увеличенный в 6
// раз: на рисунки нужно смотреть глазами. Только для разработки.
//
// Запуск: node scripts/atlas-sheet.mjs [файл.png] [--doy=195] [--scale=6] [--dryness=0.8]
import { build } from 'esbuild';
import { deflateSync } from 'node:zlib';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

let crcTable = null;

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const flag = (name, fallback) => {
  const hit = args.find((a) => a.startsWith(`--${name}=`));
  return hit === undefined ? fallback : Number(hit.slice(name.length + 3));
};
const out = args.find((a) => !a.startsWith('--')) ?? join(root, 'atlas-sheet.png');
const doy = flag('doy', 195);
const scale = Math.max(1, flag('scale', 6));
const dryness = flag('dryness', 0.8);

// Рисунки живут в TypeScript: собираем их в один модуль и запускаем.
const dir = await mkdtemp(join(tmpdir(), 'genesis-sheet-'));
const bundle = join(dir, 'sheet.mjs');
try {
  await build({
    absWorkingDir: root,
    entryPoints: ['src/scene/sheet.ts'],
    outfile: bundle,
    bundle: true,
    format: 'esm',
    platform: 'node',
    target: 'node20',
    logLevel: 'warning',
  });
  const { contactSheet } = await import(pathToFileURL(bundle).href);
  const sheet = contactSheet(doy, 365, dryness);
  await writeFile(out, png(magnify(sheet, scale)));
  console.log(`${out}  ${sheet.w * scale}×${sheet.h * scale} (×${scale}, день года ${doy})`);
} finally {
  await rm(dir, { recursive: true, force: true });
}

function magnify({ w, h, rgba }, k) {
  const W = w * k;
  const H = h * k;
  const data = new Uint8Array(W * H * 4);
  for (let y = 0; y < H; y++) {
    const sy = (y / k) | 0;
    for (let x = 0; x < W; x++) {
      const sx = (x / k) | 0;
      const s = (sy * w + sx) * 4;
      const d = (y * W + x) * 4;
      data[d] = rgba[s];
      data[d + 1] = rgba[s + 1];
      data[d + 2] = rgba[s + 2];
      data[d + 3] = rgba[s + 3];
    }
  }
  return { w: W, h: H, rgba: data };
}

/** Простейший PNG: по одному байту фильтра на строку, сжатие zlib. */
function png({ w, h, rgba }) {
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) {
    raw[y * (w * 4 + 1)] = 0;
    Buffer.from(rgba.buffer, rgba.byteOffset + y * w * 4, w * 4).copy(raw, y * (w * 4 + 1) + 1);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

function chunk(type, data) {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, 'ascii');
  const crcBuf = Buffer.concat([head.subarray(4), data]);
  const tail = Buffer.alloc(4);
  tail.writeUInt32BE(crc32(crcBuf), 0);
  return Buffer.concat([head, data, tail]);
}

function crc32(buf) {
  if (!crcTable) {
    crcTable = new Uint32Array(256);
    for (let n = 0; n < 256; n++) {
      let c = n;
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      crcTable[n] = c >>> 0;
    }
  }
  let c = 0xffffffff;
  for (const b of buf) c = (crcTable[(c ^ b) & 0xff] ?? 0) ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
