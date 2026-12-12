import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';

const read = name => readFileSync('dist/' + name, 'utf8');
const urls = read('sitemap.xml');
const origin = 'https://bykit.bycoda.codes';
for (const name of ['index.html', 'benchmarks.html', 'commands.html']) {
  const html = read(name);
  const canonical = origin + '/' + (name === 'index.html' ? '' : name);
  assert.ok(urls.includes('<loc>' + canonical + '</loc>'));
  assert.ok(html.includes('rel="canonical" href="' + canonical + '"'));
  assert.equal(html.match(/<h1\b/g)?.length, 1);
  const schema = html.match(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/);
  assert.equal(JSON.parse(schema[1])['@context'], 'https://schema.org');
  for (const [, link] of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
    const url = new URL(link.replaceAll('&amp;', '&'), canonical);
    if (url.origin !== origin) continue;
    const target = url.pathname === '/' ? 'index.html' : url.pathname.slice(1);
    assert.ok(existsSync('dist/' + target), name + ' missing ' + link);
  }
}
const index = JSON.parse(read('commands.json'));
const commands = index.groups.flatMap(group => group.commands);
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
console.log('Verified HTML, JSON-LD, site links and ' + commands.length + ' CLI commands.');
