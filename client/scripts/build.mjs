// Сборка страницы: src/main.ts -> dist/app.js (один файл), плюс index.html и app.css.
// Запуск: npm run build
import { build } from 'esbuild';
import { copyFile, mkdir, readFile, stat, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const dist = join(root, 'dist');

await mkdir(dist, { recursive: true });

// Pixi подгружает «всё для браузера» (события мыши, доступность, фильтры) динамическим
// import(), если не передать skipExtensionImports. Карта передаёт skipExtensionImports: true
// (src/map.ts) и мышь обрабатывает сама, поэтому эти модули не нужны: подменяем их пустыми,
// чтобы не тащить ~60 КиБ в app.js.
const skipPixiAutoImports = {
  name: 'skip-pixi-auto-imports',
  setup(b) {
    b.onResolve({ filter: /\/(browserAll|webworkerAll)\.mjs$/ }, (args) =>
      args.importer.includes('pixi.js') ? { path: args.path, namespace: 'pixi-empty' } : undefined,
    );
    b.onLoad({ filter: /.*/, namespace: 'pixi-empty' }, () => ({ contents: 'export {};', loader: 'js' }));
  },
};

const result = await build({
  absWorkingDir: root,
  entryPoints: ['src/main.ts'],
  outfile: 'dist/app.js',
  bundle: true,
  splitting: false,
  format: 'esm',
  platform: 'browser',
  target: 'es2022',
  minify: true,
  sourcemap: false,
  legalComments: 'eof',
  logLevel: 'warning',
  plugins: [skipPixiAutoImports],
  metafile: true,
});

// Список стороннего кода в начале app.js (лицензии MIT/ISC/BSD требуют сохранять уведомление).
const packages = new Set();
for (const input of Object.keys(result.metafile.inputs)) {
  const m = /node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(input);
  if (m) packages.add(m[1]);
}
const lines = [];
for (const name of [...packages].sort()) {
  const pj = JSON.parse(await readFile(join(root, 'node_modules', name, 'package.json'), 'utf8'));
  lines.push(` *   ${name} ${pj.version} (${pj.license})`);
}
const appJs = join(dist, 'app.js');
const banner = `/*! Genesis map page. Bundled third-party code, see each package's license:\n${lines.join('\n')}\n */\n`;
await writeFile(appJs, banner + (await readFile(appJs, 'utf8')));

for (const name of ['index.html', 'app.css']) {
  await copyFile(join(root, 'static', name), join(dist, name));
}

for (const name of ['index.html', 'app.js', 'app.css']) {
  const { size } = await stat(join(dist, name));
  console.log(`dist/${name}  ${(size / 1024).toFixed(1)} KiB`);
}
