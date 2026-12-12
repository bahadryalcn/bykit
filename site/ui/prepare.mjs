import { cp, mkdir, readFile, writeFile } from 'node:fs/promises';
import { build } from 'esbuild';

// Only public resources go into the nginx image.
await mkdir('public', { recursive: true });
for (const file of ['assets', 'robots.txt', 'llms.txt', 'sitemap.xml', 'install.sh', 'install.ps1']) {
  await cp('../' + file, 'public/' + file, { recursive: true });
}
await build({
  entryPoints: ['../styles.css', '../benchmarks.css', '../site.js', '../benchmarks.js', 'charts.jsx'],
  outdir: 'public', entryNames: '[name]', minify: true, bundle: true, jsx: 'automatic',
  external: ['*.woff2'], alias: { react: 'preact/compat', 'react-dom': 'preact/compat' },
});
const read = path => readFile(path, 'utf8');
const spec = await read('../../SPEC.md');
const intro = await read('../llms.txt');
await writeFile('public/llms-full.txt', intro + '\n\n' + spec);
await cp('../../skills/bykit/SKILL.md', 'public/skill.md');
