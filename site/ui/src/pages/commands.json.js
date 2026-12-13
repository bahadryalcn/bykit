import { version, groups } from '../commands.mjs';
import { guides } from '../guides.mjs';

export function GET({ site }) {
  return Response.json({ name: 'Bykit', version, groups,
    guides: guides.map(({ slug, title, description, sections }) => ({
      title, description, url: new URL('/' + slug + '.html', site),
      markdown: new URL('/' + slug + '.md', site),
      topics: sections.map(({ id, title }) => ({ title, url: new URL('/' + slug + '.html#' + id, site) })),
    })),
    installation: 'https://bykit.bycoda.codes/#install',
    reference: 'https://bykit.bycoda.codes/llms-full.txt',
    skill: 'https://bykit.bycoda.codes/skill.md',
    benchmarks: 'https://bykit.bycoda.codes/assets/benchmark-data.json' });
}
