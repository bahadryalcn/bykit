# Offline Bycoda turn report

## Reproduce the CLI, MCP and hook checks

Run from a checkout containing the pinned Git revision in `provider_turns.py`.
Pass paths to trusted local executables. The script copies them to temporary
profiles, so use the native Bykit and ripgrep binaries, not shell wrappers.

```sh
python bench/provider_replay.py target/debug/bykit --rg /path/to/rg --output target/replay.json
```

On Windows use `target/debug/bykit.exe`. Optional `--legacy` accepts an unpatched
0.4.29 binary. Optional `--cached-schema` compares an Antigravity
`bykit_batch.json` file against the live stdio catalogs without modifying the cache.
Only canonical requests are advertised. A client enforcing the advertised schema
locally may reject compatibility aliases before the server receives them.

The off and on profiles have separate home and PATH directories and the same
ripgrep binary. Both orders run on the same Git fixture. A third profile checks
`bykit rg` and synthetic events without external ripgrep. Each rewritten argv
is parsed and run directly, without executing a shell script. A separate temporary
profile exercises setup, doctor and uninstall. The report distinguishes configured
hooks and local handshakes from actual host loading. These checks make no model
calls and say nothing about provider token savings or a model's choice of tool.

## Review recorded turns

Run from the Bykit root with Python 3.10 or later. No provider, network request,
database, profile change or third-party dependency is involved.

```sh
python bench/provider_turns.py --input target/agent-choice --output target/agent-choice/provider-turns.json
python -m unittest discover -s bench -p test_provider_turns.py
```

Omit `--output` to print JSON. File output requires a new path. Leave the private
inputs outside Git. The report includes allowlisted labels, counts, durations,
checksums and answer flags. It omits account and session identifiers, timestamps,
raw commands, prompts and answers.

## Input contract

An audit record may add `exitCodes` aligned to the tool list (integers or
null for unavailable results). Nonzero exits count even when Host dispatch
completed. Partial evidence without a complete error list leaves the total unknown.
Optional `runtime` holds only observed, per-turn capabilities. Missing evidence
stays null. Never fill a "loaded" field from configuration alone.

```json
{
  "runtime": {
    "modelVersion": "6.1", "bykitVersion": "0.4.29", "rgVersion": "16.0.0",
    "shell": "pwsh", "workspaceMatched": true, "binaryVerified": true,
    "bykitEnabled": true, "bykitOnPath": true, "rgOnPath": true,
    "hookConfigured": true, "hookLoaded": null, "hookEvent": null,
    "hookRewritten": null, "loadedBykitTools": ["bykit_find"]
  }
}
```

- `Bon.json` and `Boff.json` contain objects keyed by model, task and repetition,
  e.g. `g3#1`. The archived runner maps `g` to Hydrogen, `h` to Haiku and `t` to
  Terra. Each value may contain `sessionId`, `answer`, the runner's original
  `correct` flag, an ordered `tools` list of titles, and `metrics` containing a
  single per-turn Host snapshot. Reused session IDs are rejected.
- Optional `bycoda-audit-1216.json` or `--audit FILE` supplies `records` with
  `arm`, `key`, `model`, `task`, `tools` (count), `calls` (model generations),
  `hostTurnMs`, `timestampMs`, `tokens`, `output`, `cacheRead`, `rgFailed` and
  zero-based `commandError` tool indices. New captures may add `retryIndices`
  identifying confirmed retry attempts. Duplicate or unpaired audit entries,
  inconsistent identities or tool counts, and invalid indices fail validation.
- Optional `bycoda_run.mjs` is read as text. The analyzer fingerprints the
  runner's three unescaped, single-quoted prompt literals with SHA-256 over
  UTF-8. A match verifies the runner file only. Actual model settings, prompt
  delivery and installed versions are not recoverable from these inputs.

## Frozen reference

The report includes prompt hashes, the reference commit and Git blob/tree IDs
from `5f15eb22f1c3c4773e4cd00bad7614415ae6cc36`. Use `git rev-parse REV:PATH`
to check a reference. These IDs do not attest any previous working tree.

| Task | Input | Expected answer |
| --- | --- | --- |
| 3 | `src/diff.rs`, SPACES in write_branches | `{"spaces":16}` |
| 4 | `src`, lines matching rows_label per file | `{"files":{"src/sql.rs":3,"src/sql/inspect.rs":2}}` |
| 5 | `site/ui/package-lock.json`, installed Astro | `{"version":"7.5.1"}` |

JSON key order does not affect correctness. Duplicate keys, extra keys, wrong
types and extra prose fail. A single fenced JSON object can be correct while
failing the strict JSON format check. The original runner score is retained.

## Interpretation

- Each group contains one model and task with both arms. Measures include known
  sample count and median. Totals require complete data. Failed answers and
  commands still contribute their observed costs.
- A visible first tool title indicates a route. A transparent hook rewrite
  cannot be inferred from it. `shell_unspecified` covers shell tools with no
  recognizable command. A known first `rg` failure overrides a generic title.
  `moreToolsAfterError` counts actions following the first failed command.
  Follow-up work may be intentional. For multi-tool turns without explicit
  retry evidence `confirmedRetries` stays null. Host completion alone never
  proves a command succeeded.
- `hostTurnMs` is observed turn latency. `modelCalls` and `toolCalls` count
  different events. `context.used` and runner polling intervals are excluded.
  Codex input includes cache reads, so subtract that share before summing.
  Claude reports disjoint buckets. The legacy Hydrogen audit lacks a separate
  cache-write counter, so its uncached input and write split remain unknown.
  `inputPlusWrites` is the residual after cache reads and output. Conflicting
  totals are withheld. No token bucket is a price.
- All legacy comparisons withhold `tokenSavingsPct`. The captures cannot prove
  equal per-turn prompts, model settings, checkout, PATH, tools and isolation.
  `comparisonBlockedBy` lists further issues such as missing `rg`, run order,
  format failures and unmatched trials. The archived run put all on trials
  first. For a controlled rerun, alternate the order, pin the same model,
  prompt, permissions and tool versions, and test missing tools separately.
