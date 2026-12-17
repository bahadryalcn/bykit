# Bykit website

From this directory run `npm ci`, then `npm run build` and `npm test`.
Use `npm run dev` for local Astro development. Restart dev after changing the
shared assets, CSS, CLI spec, llms.txt or benchmark data in the parent directory.

Astro builds static HTML with PanelUI Web components rendered at build time.
Only the interactive benchmark charts use the Preact bundle. The Docker build
copies the generated dist directory into nginx. Build from the repository root
with `docker build -f site/Dockerfile .`.

Run `node check-headers.mjs https://bykit.bycoda.codes` after deployment to
check the nginx response headers and any Cloudflare Precursor injections.
Use the container URL to run the same checks at the origin. Only HTML receives
a fresh script nonce. Keep it out of shared caches and conditional responses.

Run `python bench/release_data.py --check` at the repository root before release.
The release script updates the Astro pages and the static benchmark dataset.
Command names and groups live in src/commands.mjs. Their usage and descriptions
come from the individual command entries in ../llms.txt.

The command breakdown uses the same matched pairs as the main benchmark.
The log replay sample in `../assets/run-sample.json` is independent. It keeps
its original version and date when the benchmark dataset changes. Only publish
aggregate counts, with no log contents, commands, file paths or session IDs.
The largest three logs are ranked by input log tokens. Both the platform split
and the shorter/longer split must reconcile to the same totals.

The Windows experiments are archived separately from current results. Regenerate that snapshot with `node generate-windows-preview.mjs`.
This reads the saved Windows reports in `target/replace-audit/pairs.json`,
`target/symbol-audit/windows.json` and `target/tree-audit/windows.json` from the
repository root. It writes `src/windows-preview.json` for offline site builds.
