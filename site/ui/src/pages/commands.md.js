import { groups, version } from '../commands.mjs';

export function GET() {
  const sections = groups.map(({ title, commands }) => [
    '## ' + title,
    ...commands.map(({ usage, description, url }) => '- [`' + usage + '`](' + url + ') ' + description),
  ].join('\n'));
  return new Response(['# Bykit ' + version + ' command reference', ...sections].join('\n\n') + '\n',
    { headers: { 'Content-Type': 'text/markdown; charset=utf-8' } });
}
