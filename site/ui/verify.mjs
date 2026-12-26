import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { examples, exampleRows, explainExample, buildMatchedPairs, pairKey } from '../benchmark-examples.mjs';
import { guides } from './src/guides.mjs';
import { comparisons } from './src/quick-compare.mjs';
import windowsPreview from './src/windows-preview.json' with { type: 'json' };
import trials from './src/terra-trials.json' with { type: 'json' };

const read = name => readFileSync('dist/' + name, 'utf8');
const decode = text => text.replaceAll('&quot;', '"').replaceAll('&#39;', "'")
  .replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&amp;', '&');
const urls = read('sitemap.xml');
const origin = 'https://bykit.bycoda.codes';
const pages = ['index.html', 'benchmarks.html', 'commands.html', ...guides.map(g => g.slug + '.html')];
for (const name of pages) {
  const html = read(name);
  for (const anchor of html.match(/<a\s[^>]+>/g) ?? []) {
    if (anchor.includes('href="https://github.com/bahadryalcn/bykit')) assert.match(anchor, /data-umami-event="github_click"/);
    if (anchor.includes('href="https://www.npmjs.com/package/bykit"')) assert.match(anchor, /data-umami-event="npm_click"/);
  }
  const menu = html.match(/<nav[^>]*id="mobile-nav"[^>]*>(.*?)<\/nav>/s)?.[1];
  assert.ok(menu && html.includes('popovertarget="mobile-nav"'), name + ' needs a mobile menu');
  for (const [, href] of html.match(/<nav class="header-links".*?<\/nav>/s)[0].matchAll(/href="([^"]+)"/g)) {
    assert.ok(menu.includes('href="' + href + '"'), name + ' mobile menu missing ' + href);
  }
  const canonical = origin + '/' + (name === 'index.html' ? '' : name);
  assert.ok(urls.includes('<loc>' + canonical + '</loc>'));
  assert.ok(html.includes('rel="canonical" href="' + canonical + '"'));
  assert.equal(html.match(/<h1\b/g)?.length, 1);
  assert.doesNotMatch(html, /noindex|nosnippet/i);
  const schema = html.match(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/);
  assert.equal(JSON.parse(schema[1])['@context'], 'https://schema.org');
  for (const [, link] of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
    const url = new URL(link.replaceAll('&amp;', '&'), canonical);
    if (url.origin !== origin) continue;
    const target = url.pathname === '/' ? 'index.html' : url.pathname.slice(1);
    assert.ok(existsSync('dist/' + target), name + ' missing ' + link);
    if (url.hash && target.endsWith('.html')) {
      assert.ok(read(target).includes('id="' + url.hash.slice(1) + '"'), name + ' broken anchor ' + link);
    }
  }
}
const index = JSON.parse(read('commands.json'));
const data = JSON.parse(read('assets/benchmark-data.json'));
const results = read('benchmarks.html');
const trialBlock = results.match(/<section[^>]*id="agent-trials"[^>]*>.*?<\/section>/s)?.[0];
assert.ok(results.includes('href="#agent-trials"') && trialBlock?.includes(trials.version + ' development build'));
assert.equal(trials.model, 'gpt-6.1-terra');
assert.equal(trials.effort, 'low');
assert.equal(trials.rounds, 1);
assert.deepEqual(Object.keys(trials.measurements).sort(), ['log', 'sql', 'trace']);
for (const {raw, new: enabled} of Object.values(trials.measurements)) {
  assert.deepEqual(raw.bykitCalls, []);
  assert.ok(enabled.bykitCalls.length > 0);
  for (const arm of [raw, enabled]) {
    assert.equal(arm.correct, true);
    const uncached = arm.uncachedInput + arm.output_tokens;
    assert.equal(uncached + arm.cached_input_tokens, arm.total);
    assert.ok(trialBlock.includes(arm.total.toLocaleString('en-US')));
    assert.ok(trialBlock.includes(uncached.toLocaleString('en-US') + ' excluding cache reads'));
  }
}

// Log replays have a separate observation date and contain aggregates only.
const sample = JSON.parse(read('assets/run-sample.json'));
assert.deepEqual(Object.keys(sample).sort(), ['bykitVersion', 'date', 'largestThreeLogs',
  'method', 'outcomes', 'platforms', 'scope', 'tokenizer']);
assert.deepEqual(Object.keys(sample.platforms).sort(), ['macos', 'windows']);
assert.deepEqual(Object.keys(sample.outcomes).sort(), ['longer', 'shorter']);
const { windows, macos } = sample.platforms;
const { shorter, longer } = sample.outcomes;
const top = sample.largestThreeLogs;
const counts = ['rawTokens', 'runs', 'summaryTokens'];
for (const bucket of [windows, macos, top, shorter, longer]) {
  assert.deepEqual(Object.keys(bucket).sort(), counts);
  for (const key of counts) assert.ok(Number.isSafeInteger(bucket[key]) && bucket[key] > 0);
}
assert.equal(top.runs, 3);
assert.ok(shorter.rawTokens > shorter.summaryTokens && longer.rawTokens < longer.summaryTokens);
const total = {};
const rest = {};
for (const key of counts) {
  total[key] = windows[key] + macos[key];
  assert.equal(total[key], shorter[key] + longer[key], 'Inconsistent sample ' + key);
  rest[key] = total[key] - top[key];
  assert.ok(rest[key] > 0);
}
const digits = n => n.toLocaleString('en-US');
for (const [page, groups] of [[read('index.html'), [total]], [results, [total, rest, windows, macos]]]) {
  const block = page.match(/<section[^>]*id="run-logs"[^>]*>.*?<\/section>/s)?.[0];
  assert.ok(block?.includes(sample.date) && block.includes('v' + sample.bykitVersion));
  assert.match(block, /output size only/);
  const plots = block.split(/id="run-group-\d+"/).slice(1);
  assert.equal(plots.length, groups.length);
  groups.forEach(({ rawTokens, summaryTokens, runs }, i) => {
    const plot = plots[i];
    assert.ok(plot.includes(((1 - summaryTokens / rawTokens) * 100).toFixed(1) + '%'));
    assert.ok(plot.includes(digits(rawTokens - summaryTokens) + ' fewer tokens across ' + runs + ' saved logs'));
    for (const value of [rawTokens, summaryTokens]) assert.ok(plot.includes('>' + digits(value) + '<'));
  });
}
assert.ok(results.includes(longer.runs + ' were longer') && results.includes(digits(longer.summaryTokens - longer.rawTokens) + ' tokens in total'));
assert.ok(results.includes('href="#by-command"') && results.includes('href="#run-logs"'));
assert.ok(results.includes('id="task-picker"') && !results.includes('id="example-choices"'));
// A temporary loading row above the views shifts deep-linked content when it disappears.
for (const [view, status] of [['measured', 'task-message'], ['matrix', 'load-message']]) {
  const section = results.split('id="' + view + '"')[1].split('</section>')[0];
  assert.ok(section.includes('id="' + status + '"'), 'Loading status must stay inside ' + view);
}
const preview = results.match(/<section[^>]*id="windows-preview"[^>]*>.*?<\/section>/s)?.[0];
assert.ok(preview, 'Missing archived Windows section');
assert.match(preview, /Archived Windows experiments/);
assert.match(preview, /Benchmark-only on disposable fixtures/);
assert.match(preview, /The release aggregate excludes these results/);
assert.deepEqual(windowsPreview.groups.map(group => group.id), ['rollback', 'direct', 'symbol', 'tree']);
for (const { id, rows } of windowsPreview.groups) {
  const table = preview.split('aria-labelledby="windows-preview-' + id + '"')[1]?.split('</table>')[0];
  assert.ok(table, 'Missing Windows preview table for ' + id);
  assert.match(table, /Small fixture/);
  assert.match(table, /Large fixture/);
  const rendered = [...table.matchAll(/<tr\b[^>]*>\s*<th scope="row"[^>]*>(.*?)<\/tr>/gs)];
  assert.equal(rendered.length, rows.length);
  for (const [index, { arm, baseline, small, large }] of rows.entries()) {
    const row = decode(rendered[index][1]);
    assert.ok(row.includes('>' + arm + '</code>'), id + ' missing ' + arm);
    assert.equal(row.includes('>Baseline</small>'), baseline);
    const cells = [...row.matchAll(/<td\b[^>]*>(.*?)<\/td>/gs)].map(match => match[1]);
    assert.equal(cells.length, 2);
    for (const [fixture, { ms, tokens }] of [small, large].entries()) {
      assert.ok(cells[fixture].includes('>' + ms.toFixed(2) + ' ms</span>'), arm);
      assert.ok(cells[fixture].includes('>' + tokens.toLocaleString('en-US') + ' tokens</small>'), arm);
    }
  }
}
// The first screen must be complete without fetching the explorer data or running scripts.
for (const file of ['index.html', 'benchmarks.html']) {
  const html = read(file);
  const opening = html.indexOf('id="compare"');
  assert.ok(opening > 0 && opening < html.indexOf(file === 'index.html' ? 'id="examples"' : 'class="bench-nav'));
  for (const [label, items] of comparisons) {
    const group = html.split('data-group="' + label + '"')[1]?.split('</div>')[0];
    assert.ok(group, file + ' missing ' + label);
    for (const key of ['tokens', 'medianMs']) {
      const table = group.split('data-measure="' + key + '"')[1]?.split('</table>')[0];
      assert.ok(table, file + ' missing ' + key);
      const rows = table.split('<tr data-case=').slice(1);
      assert.equal(rows.length, items.length);
      for (const [i, [id, rival]] of items.entries()) {
        const sample = exampleRows(data, examples.find(example => example.id === id));
        const base = sample.find(row => row.baseline);
        const other = sample.find(row => row.tool === rival);
        assert.ok(base.eligible && other.eligible && base.outputScope === other.outputScope);
        assert.equal(base.tool, 'bykit');
        const row = rows[i].split('</tr>')[0];
        assert.ok(row.includes('#' + id + '"'));
        const label = data.tools.find(tool => tool.id === rival).label;
        assert.deepEqual([...row.matchAll(/<td data-label="([^"]+)"/g)].map(m => decode(m[1])),
          ['Bykit', label], file + ' mobile comparison labels for ' + id);
        for (const item of [base, other]) {
          const n = item[key].toLocaleString('en-US', { maximumFractionDigits: 2 });
          assert.ok(row.includes('>' + n + (key === 'tokens' ? '' : ' ms') + '</td>'), file + ' ' + id + ' ' + key);
        }
      }
    }
  }
}
for (const example of examples) {
  const rows = exampleRows(data, example);
  assert.ok(rows.length, 'No release data for ' + example.id + ': ' + example.workload);
  const summary = read('benchmarks.html');
  assert.ok(summary.includes('id="' + example.id + '"') && summary.includes(example.title), example.id);
  assert.ok(explainExample(example, rows).length > 0);
}
assert.equal(index.version, data.bykitVersion);
assert.deepEqual(index.guides.map(g => g.url), guides.map(g => origin + '/' + g.slug + '.html'));
for (const [i, guide] of guides.entries()) {
  const html = read(guide.slug + '.html');
  const md = read(guide.slug + '.md');
  const entry = index.guides[i];
  const htmlSamples = Array.from(html.matchAll(/<pre\b[^>]*><code\b[^>]*>([\s\S]*?)<\/code><\/pre>/g), m => decode(m[1]));
  const mdSamples = Array.from(md.matchAll(/^```(?:sh|json)\n([\s\S]*?)\n```$/gm), m => m[1]);
  assert.deepEqual(htmlSamples, mdSamples, guide.slug + ' examples differ');
  assert.ok(read('index.html').includes('href="/' + guide.slug + '.html"'));
  assert.ok(read('llms.txt').includes(entry.markdown) && read('llms.txt').includes(entry.url));
  assert.ok(html.includes('type="text/markdown"') && html.includes('href="/' + guide.slug + '.md"'));
  assert.ok(md.includes('Bykit ' + index.version) && md.includes(guide.lead));
  assert.doesNotMatch(html, /<script src=/);
  for (const [j, section] of guide.sections.entries()) {
    assert.equal(entry.topics[j].url, entry.url + '#' + section.id);
    for (const row of section.metrics ?? []) {
      assert.ok(md.includes('| ' + row.join(' | ') + ' |'));
      for (const cell of row) assert.ok(html.includes('>' + cell + '<'));
    }
    assert.ok(html.includes('id="' + section.id + '"') && md.includes('## ' + section.title));
    for (const sample of [section.code, section.run, section.request].filter(Boolean)) {
      assert.ok(htmlSamples.includes(sample), section.id);
    }
    if (section.lang === 'json') JSON.parse(section.code);
    if (section.request) JSON.parse(section.request);
  }
}
for (const [page, name] of [['index', 'overview'], ['commands', 'commands'], ['benchmarks', 'benchmarks']]) {
  assert.ok(read(page + '.html').includes('href="/' + name + '.md"'));
  assert.ok(read(name + '.md').startsWith('# '));
}
assert.equal(read('overview.md'), read('llms.txt'));
assert.equal(read('commands.md').match(/commands\.html#/g)?.length, read('llms.txt').match(/^- `bykit \w+/gm)?.length);
assert.ok(read('benchmarks.md').includes('benchmark-data.json'));

// Check each public claim against this release's raw rows, including when
// optional variants have fewer tokens or finish sooner than the baseline.
const guideRivals = new Map([
  ['local-paths', 'rtk'], ['small', 'rg'], ['search', 'rg'],
  ['local-counts', 'git'], ['local-patch', 'git'],
]);
for (const { sections, lead, slug } of guides) {
  for (const { id, metrics } of sections.filter(section => section.metrics)) {
    assert.ok(guideRivals.has(id), 'Unexpected comparison ' + id);
    const rows = exampleRows(data, examples.find(e => e.id === id && e.platform === 'windows'));
    const base = rows.find(row => row.baseline && row.tool === 'bykit');
    const other = rows.find(row => row.tool === guideRivals.get(id) && row.eligible);
    assert.ok(base.eligible && base.outputScope === other.outputScope, id);
    const expected = [base, other].map(row => {
      assert.equal(row.status, 'complete', id);
      return [row.variant, row.tokens.toLocaleString('en-US'), row.medianMs.toFixed(2)];
    });
    assert.deepEqual(metrics, expected, id + ' must use the default comparison');
    for (const [, tokens, time] of expected) {
      if (id !== 'small') assert.ok(lead.includes(tokens), slug + ' token summary');
      if (id === 'local-paths' || id === 'search') assert.ok(lead.includes(time + ' ms'), slug + ' time summary');
    }
    guideRivals.delete(id);
  }
}
assert.equal(guideRivals.size, 0, 'Missing comparison guide measurements');
const rtkSearch = exampleRows(data, examples.find(e => e.id === 'rtk')).filter(row => row.tool === 'rtk');
assert.deepEqual(rtkSearch.map(row => row.status), ['failed', 'failed', 'failed']);

// Aggregate pairs are deduplicated across suites deterministically and match the rendered pages.
const aggregatePairs = buildMatchedPairs(data.rows);
const perCommand = new Map();
for (const { base, rival } of aggregatePairs) {
  const command = base.variant.match(/^bykit (\w+)\b/)?.[1];
  assert.ok(command && Number.isFinite(base.tokens) && rival.tokens > 0);
  if (!perCommand.has(command)) perCommand.set(command, []);
  perCommand.get(command).push(100 * (base.tokens - rival.tokens) / rival.tokens);
}
assert.equal(results.match(/<details data-command="/g)?.length, perCommand.size);
for (const [command, changes] of perCommand) {
  changes.sort((a, b) => a - b);
  const n = changes.length;
  const median = (changes[Math.floor((n - 1) / 2)] + changes[Math.floor(n / 2)]) / 2;
  const label = Math.abs(median) < .05 ? 'No change' : Math.abs(median).toFixed(1) + (median < 0 ? '% fewer' : '% more');
  const row = results.split('data-command="' + command + '"')[1]?.split('</summary>')[0];
  assert.ok(row?.includes('bykit ' + command + '</code>') && row.includes('>' + n + '<') && row.includes(label), command + ' median');
}
const aggregateKeys = aggregatePairs.map(({ base, rival }) => pairKey(base, rival));
assert.equal(new Set(aggregateKeys).size, aggregatePairs.length);
assert.equal(aggregatePairs.length, 220);
const byPlatform = new Map();
for (const { base, rival } of aggregatePairs) {
  assert.equal(base.tool, 'bykit');
  assert.equal(base.baseline, true);
  assert.ok(!base.variant.endsWith('--quiet') && !base.variant.endsWith('--no-line-numbers'));
  byPlatform.set(base.platform, (byPlatform.get(base.platform) ?? 0) + 1);
  if (rival.tool === 'git' && ['File list', 'Change summary', 'Unified patch'].includes(base.outputScope)) {
    assert.equal(base.suite, 'Usual tools');
  }
}
assert.deepEqual(Object.fromEntries(byPlatform), { windows: 74, linux: 74, macos: 72 });
const rgControls = pairs => pairs.filter(({ base, rival }) => base.outputScope === 'Search results' && rival.tool === 'rg');
assert.equal(rgControls(aggregatePairs).length, 6);
assert.ok(rgControls(aggregatePairs).every(({ base }) => base.suite === 'Usual tools'));
assert.equal(rgControls(buildMatchedPairs(data.rows.filter(row => row.suite === 'Agent tools'))).length, 6);
const reversedMap = new Map(buildMatchedPairs([...data.rows].reverse()).map(({ base, rival }) => [pairKey(base, rival), base.suite]));
assert.deepEqual(reversedMap, new Map(aggregatePairs.map(({ base, rival }) => [pairKey(base, rival), base.suite])));
const savings = aggregatePairs.map(({ base, rival }) => 100 * (1 - base.tokens / rival.tokens)).sort((a, b) => a - b);
const mid = Math.floor(savings.length / 2);
const medianSaving = (savings.length % 2 ? savings[mid] : (savings[mid - 1] + savings[mid]) / 2).toFixed(1) + '%';
assert.ok(read('benchmarks.html').includes(medianSaving + '<!--/bench--> fewer tokens at the median across <!--bench:matched.count-->' + aggregatePairs.length));
assert.ok(read('index.html').includes('<!--bench:windows.count-->' + byPlatform.get('windows') + '<!--/bench--> comparisons on Windows Server 2025'));
// Per-suite filtering preserves reference rivals inside that suite.
const linuxTokfPairs = buildMatchedPairs(data.rows.filter(r => r.platform === 'linux' && r.suite === 'tokf'));
assert.deepEqual(new Set(linuxTokfPairs.map(({ rival }) => rival.tool)), new Set(['git', 'rtk', 'tokf']));
// Suite priority is independent of measured performance.
const syntheticDup = [
  { platform: 'windows', suite: 'Agent tools', scale: 'large', workload: 'Change counts (60 files)', outputScope: 'Change summary', tool: 'bykit', variant: 'bykit diff --all', status: 'complete', eligible: true, baseline: true, tokens: 1, medianMs: 0.1 },
  { platform: 'windows', suite: 'Agent tools', scale: 'large', workload: 'Change counts (60 files)', outputScope: 'Change summary', tool: 'git', variant: 'git diff --numstat', status: 'complete', eligible: true, baseline: false, tokens: 900, medianMs: 99 },
  { platform: 'windows', suite: 'Usual tools', scale: 'large', workload: 'Change counts (60 files)', outputScope: 'Change summary', tool: 'bykit', variant: 'bykit diff --all', status: 'complete', eligible: true, baseline: true, tokens: 696, medianMs: 116.8 },
  { platform: 'windows', suite: 'Usual tools', scale: 'large', workload: 'Change counts (60 files)', outputScope: 'Change summary', tool: 'git', variant: 'git diff --numstat', status: 'complete', eligible: true, baseline: false, tokens: 824, medianMs: 83.6 },
];
const chosenSynthetic = buildMatchedPairs(syntheticDup);
assert.equal(chosenSynthetic.length, 1);
assert.equal(chosenSynthetic[0].base.suite, 'Usual tools');

for (const file of ['index.html', 'commands.html', 'benchmarks.html', 'skill.md', 'llms.txt', 'llms-full.txt']) {
  const releaseContent = file === 'benchmarks.html' ? results.replace(preview, '') : read(file);
  assert.doesNotMatch(releaseContent, /unreleased|not in released CLI packages/i, file);
}
assert.ok(results.includes('id="sessions"') && results.includes('href="#sessions"'));
for (const row of [...data.sessions.browser, ...data.sessions.probes]) {
  assert.ok(results.includes(row.name) && results.includes(row.ms + ' ms'), row.name);
}
for (const row of data.sessions.worker) {
  for (const field of ['coldCli', 'first', 'warmCli', 'warm']) assert.ok(results.includes(row[field] + ' ms'));
}
const commands = index.groups.flatMap(group => group.commands);
for (const name of ['context', 'impact', 'inspect', 'diagnose', 'daemon']) {
  assert.ok(commands.some(command => command.name === name), name);
}
const guide = read('commands.html');
const listed = new Set(Array.from(read('llms.txt').matchAll(/^- `bykit (\w+)/gm), m => m[1]));
assert.deepEqual(new Set(commands.map(command => command.name)), listed);
assert.equal(new Set(commands.map(command => command.name)).size, commands.length);
for (const command of commands) {
  assert.ok(guide.includes('id="' + command.name + '"'));
  assert.ok(command.usage.startsWith('bykit ' + command.name));
  assert.ok(command.description && !command.description.startsWith('- '));
}
assert.ok(!guide.includes('<script src='));
assert.ok(!read('index.html').includes('charts.js'));
assert.ok(read('benchmarks.html').includes('bykit find --all'));
assert.ok(read('llms-full.txt').includes('## MCP stdio'));
assert.ok(read('robots.txt').includes(origin + '/sitemap.xml'));
assert.ok(read('charts.js').length > 0);
console.log('Verified ' + pages.length + ' HTML pages, JSON-LD, links, ' + guides.length +
  ' Markdown guides, ' + examples.length + ' benchmark tasks and ' + commands.length + ' CLI commands.');
