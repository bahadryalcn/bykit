import { version, groups } from '../commands.mjs';

export function GET() {
  return Response.json({ name: 'Bykit', version, groups,
    installation: 'https://bykit.bycoda.codes/#install',
    reference: 'https://bykit.bycoda.codes/llms-full.txt',
    skill: 'https://bykit.bycoda.codes/skill.md',
    benchmarks: 'https://bykit.bycoda.codes/assets/benchmark-data.json' });
}
