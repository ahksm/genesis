// Листы с рисунками персонажей в PNG: настроения, толпа из 50 агентов, позы,
// портреты. Только для разработки: на рисунки нужно смотреть глазами.
//
// Запуск: node scripts/character-sheet.mjs [папка] [--scale=6] [--only=moods,crowd,poses,portraits]
import { build } from 'esbuild';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { magnify, png } from './png.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const flag = (name, fallback) => {
  const hit = args.find((a) => a.startsWith(`--${name}=`));
  return hit === undefined ? fallback : hit.slice(name.length + 3);
};
const out = args.find((a) => !a.startsWith('--')) ?? join(root, 'character-sheets');
const scale = Math.max(1, Number(flag('scale', 6)));
const only = String(flag('only', 'moods,crowd,poses,portraits')).split(',');
const idsFlag = flag('ids', '');
const ids = idsFlag ? String(idsFlag).split(',').map(Number) : null;

const dir = await mkdtemp(join(tmpdir(), 'genesis-chars-'));
const bundle = join(dir, 'sheet.mjs');
try {
  await build({
    absWorkingDir: root,
    entryPoints: ['src/scene/sheet-characters.ts'],
    outfile: bundle,
    bundle: true,
    format: 'esm',
    platform: 'node',
    target: 'node20',
    logLevel: 'warning',
  });
  const m = await import(pathToFileURL(bundle).href);
  await mkdir(out, { recursive: true });
  const sheets = {
    moods: () => m.moodSheet(),
    crowd: () => m.crowdSheet(),
    poses: () => m.poseSheet(),
    portraits: () => m.portraitSheet(),
    faces: () => m.faceSheet(),
    zoom: () => m.portraitZoomSheet(ids ?? undefined),
    special: () => m.specialSheet(),
    family: () => m.familySheet(),
  };
  for (const name of only) {
    const make = sheets[name];
    if (!make) continue;
    const sheet = make();
    // Портреты рисуются на сетке 32×32 и показываются в 3–4 раза крупнее.
    const k = name === 'portraits' ? Math.min(scale, 4) : scale;
    const file = join(out, `${name}-x${k}.png`);
    await writeFile(file, png(magnify(sheet, k)));
    console.log(`${file}  ${sheet.w * k}×${sheet.h * k}`);
  }
} finally {
  await rm(dir, { recursive: true, force: true });
}
