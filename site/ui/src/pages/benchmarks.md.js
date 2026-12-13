import { readFileSync } from 'node:fs';
import { version } from '../commands.mjs';

export function GET() {
  const overview = readFileSync('public/llms.txt', 'utf8');
  const start = overview.indexOf('## Verified Benchmark Highlights');
  if (start < 0) throw new Error('Missing verified benchmark summary');
  return new Response('# Bykit ' + version + ' benchmarks\n\n' + overview.slice(start),
    { headers: { 'Content-Type': 'text/markdown; charset=utf-8' } });
}
