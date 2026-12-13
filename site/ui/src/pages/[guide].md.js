import { guides } from '../guides.mjs';
import { version } from '../commands.mjs';

export function getStaticPaths() {
  return guides.map(guide => ({ params: { guide: guide.slug }, props: { guide } }));
}

export function GET({ props: { guide }, site }) {
  const url = new URL('/' + guide.slug + '.html', site);
  const block = (code, lang = 'sh') => ['```' + lang, code, '```'].join('\n');
  const parts = ['# ' + guide.title, '[Bykit ' + version + '](' + url + ')', guide.lead];
  for (const { title, intro, metrics, code, lang, run, note, request, links } of guide.sections) {
    parts.push('## ' + title, intro);
    if (metrics) parts.push(['| Command variant | Tokens | Median (ms) |', '| --- | ---: | ---: |',
      ...metrics.map(row => '| ' + row.join(' | ') + ' |')].join('\n'));
    if (code) parts.push(block(code, lang));
    if (run) parts.push(block(run));
    if (note) parts.push(note);
    if (request) parts.push(block(request, 'json'));
    parts.push(links.map(([label, href]) => '[' + label + '](' + new URL(href, url) + ')').join(' · '));
  }
  return new Response(parts.join('\n\n') + '\n', { headers: { 'Content-Type': 'text/markdown; charset=utf-8' } });
}
