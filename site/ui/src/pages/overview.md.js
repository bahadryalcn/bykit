import { readFileSync } from 'node:fs';

export function GET() {
  return new Response(readFileSync('public/llms.txt'), { headers: { 'Content-Type': 'text/markdown; charset=utf-8' } });
}
