// Check the serving layer, which is absent from the Astro build and dev server.
import assert from 'node:assert/strict';

const origin = process.argv[2];
if (!origin) throw new Error('Pass the nginx or deployed site URL');
const nonces = new Set();
const beacon = 'https://static.cloudflareinsights.com/beacon.min.js';
let injected = 0;

for (const path of ['/', '/benchmarks.html']) {
  for (const conditional of [false, true]) {
    const headers = { Accept: 'text/html' };
    if (conditional) headers['If-Modified-Since'] = 'Sat, 01 Jan 2050 00:00:00 GMT';
    const response = await fetch(new URL(path, origin), { headers, redirect: 'error' });
    assert.equal(response.status, 200, path);
    assert.match(response.headers.get('cache-control') ?? '', /\bno-store\b/);
    const policy = response.headers.get('content-security-policy') ?? '';
    const scripts = policy.match(/(?:^|;)\s*script-src\s+([^;]+)/)?.[1] ?? '';
    const nonce = scripts.match(/'nonce-([0-9a-f]{32})'/)?.[1];
    assert.ok(nonce && !nonces.has(nonce), path + ' needs a fresh script nonce');
    nonces.add(nonce);
    assert.deepEqual(new Set(scripts.split(/\s+/)), new Set([
      "'self'", 'https://stats.bycoda.codes', "'nonce-" + nonce + "'", beacon, beacon + '/',
    ]));
    assert.match(policy, /connect-src 'self' https:\/\/stats\.bycoda\.codes;/);
    assert.doesNotMatch(policy, /unsafe-inline|unsafe-eval/);
    const html = await response.text();
    assert.equal(html.match(/src="https:\/\/stats\.bycoda\.codes\/script\.js"/g)?.length, 1);
    // Cloudflare can omit Precursor on individual requests, including at origin.
    for (const [, attrs] of html.matchAll(/<script\b([^>]*)>\s*window\.__CF\$cv\$params\s*=/gi)) {
      assert.ok(attrs.includes('nonce="' + nonce + '"'), path + ' Precursor nonce mismatch');
      injected++;
    }
  }
}

const markdown = await fetch(new URL('/', origin), { headers: { Accept: 'text/markdown' } });
assert.match(markdown.headers.get('content-type') ?? '', /^text\/markdown/);
assert.doesNotMatch(markdown.headers.get('content-security-policy') ?? '', /nonce-|cloudflareinsights/);
assert.doesNotMatch(await markdown.text(), /<script\b/i);
console.log('Verified %d distinct HTML nonces, %d injected scripts and Markdown negotiation.', nonces.size, injected);
