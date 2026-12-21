# Release benchmark checks

Each release carries a `bykit-vVERSION-benchmarks.json` asset covered by
`SHA256SUMS`. It records the source commit, reference tag, measurements,
losses, decision and fixes due on the next release. The publish job runs
the check before GitHub, npm, Homebrew or registry publication. A failed
comparison leaves a workflow artifact for diagnosis. Missing or invalid
evidence stops publication even if no comparison can be produced.

## v0.4.33

This release uses a one-time **16-prompt check**. Terra 6.1 at low effort
ran eight tasks once with Bykit and once without, alternating which arm ran
first. Both arms answered all eight correctly. The control had no Bykit calls.
The enabled arm used Bykit in every task, with ten calls in total. During
repair, `inspect pricing -d` found no declaration and exited with code 1.
The model recovered and the repair passed its tests. The failed command
and its cost remain in the [numeric record](results/ai/0.4.33.quick.json).

| Eight tasks | Control | Bykit |
| --- | ---: | ---: |
| Total tokens including cache reads | 311,327 | 309,949 |
| Uncached input plus output | 57,555 | 41,539 |
| Wall time | 73.859 s | 79.063 s |
| Tool calls | 11 | 12 |

The log and trace tasks reduced total tokens by 13,790 and 19,855 respectively.
Repair added 31,772. This single round measures neither billing nor typical
savings across providers. The Windows binary came from the
[five-platform build](https://github.com/bahadryalcn/bykit/actions/runs/50783602556)
of `aabca2b`. The [machine preflight](results/candidates/0.4.33/e0a11dc/README.md)
used a separate build before two MCP descriptions were shortened.

**The machine preflight failed.** 190 of 391 cases exceeded at least one
limit. The [327 bounded exceptions](exceptions/v0.4.33.json) allow this release
to ship the new inspection, SQL and diagnostic features while keeping every
original target due at the next stable release. The
[paired diagnostics](results/candidates/0.4.33/aabca2b/README.md) did not
reproduce every loss, but some latency regressions remain unresolved.

The asset stores this run under `quickAI`. The full 128-prompt comparison
was skipped. The next full comparison retains the last full development
reference and the machine targets in `nextRelease`. To import the private
trials offline, run `python bench/record_ai.py DIRECTORY --quick`.
Only adding `--live --codex PATH` spends quota, up to 16 prompts with
`--quick`. Future stable releases still require the full check below.

## Stable releases

1. [Refresh all three platforms](../docs/benchmarks.md#refresh-a-release)
   for the exact version being tagged. Keep the Windows release binary.
   The raw reports remain in `bench/results/current` at each Git tag.
   When reusing a tested release build, supply its recorded SHA-256 to
   `bench/refresh-windows.ps1 -ExpectedSha256 HASH` alongside the usual arguments.
   This verifies the existing binary instead of rebuilding. Both paths check
   the version and confirm the binary still matches the bgrep report at the end.
   Run the local checks first to catch regressions before spending model quota.
   For versions after 0.4.33, also pass the previous stable asset with `--previous`.

```powershell
python bench/release_guard.py --preflight --tag v0.4.33 --previous-tag v0.4.32 --output target/preflight.json
```

   The diagnostic excludes AI trials and proposed exceptions. It preserves
   earlier targets and noise limits. Even a clean diagnostic has `passed: false`
   and cannot serve as a release asset.

2. Record the [eight fixed tasks](../docs/ai-compare.md#eight-tasks-with-paired-controls)
   using the same Windows executable as the bgrep report. Use a fresh private
   directory under `target`. The live command spends quota on up to **128
   prompts**. It requires the authenticated native Codex and Antigravity
   CLIs on Windows. CI never calls a paid model.

```powershell
python bench/record_ai.py target/ai-compare/0.4.33 --live --codex "$env:CODEX_EXE"
```

   To check one model first, add `--live-model gpt-6.1-terra` to that command.
   This keeps the same arm order and saves only private trials. Remove the filter
   to resume missing slots. An incorrect answer stops further paid prompts and
   stays in the trial directory. Fix the cause before testing a new candidate.
   Publication still requires all four models and both rounds.

   The runner alternates the control and candidate, twice per task, on
   Terra 6.1, Astra 6.3, Neon 4 and Helium at low effort. It resumes missing
   slots in the same directory. Keep all attempts. Each model must have at
   least one recorded Bykit call across the enabled arm. To import an existing run,
   omit `--live --codex ...`. The directory must contain `bykit.exe` and the
   `terra`, `astra`, `neon-checked` and `helium-checked` directories, each with
   `{1,2}-{raw,new}-TASK.json` files. Keep private transcripts and command
   strings out of Git. Commit only the generated numeric record under
   `bench/results/ai/VERSION.json`. For a rebuilt, unpublished candidate,
   move its previous numeric record to the original private run directory
   and use a new directory for the replacement. Never replace a published record.

3. Check the candidate before tagging. For the first transition the local
   `v0.4.32` tag supplies the CLI data. The separate
   [development reference](results/ai/dev-cabddb9ace92.json) contains the
   first complete paired AI measurement, identified by binary digest.
   It was measured after 0.4.32 and is not a measurement of that stable binary.

```powershell
python bench/release_guard.py --tag v0.4.33 --previous-tag v0.4.32 --output target/decision.json
```

   For later versions use the last published stable asset. The release job
   downloads it and verifies the checksum automatically. Example local check
   for a subsequent release, with the previous asset downloaded into `target`.

```powershell
python bench/release_guard.py --tag v0.4.34 --previous-tag v0.4.33 --previous target/bykit-v0.4.33-benchmarks.json --output target/decision.json
```

## Check a suspected machine effect

To distinguish release changes from differences between runners, compare
the published executable with the tested build on the same host. Use
`--preflight --paired-binaries OLD NEW` with the two stable version numbers
and a separate output file. The report includes all six samples, both digests
and per-fixture medians. Its scope is the 34 synthetic CLI/MCP fixtures.
It never overrides a loss in the three-platform measurements.

On GitHub, dispatch **Refresh benchmarks** with `paired_tag` set to the
previous stable tag. Each runner checks the published archive against
`SHA256SUMS`, builds the selected commit and measures the two versions in
alternating order. Inspect the `paired-linux` and `paired-macos` artifacts
even if the diagnostic fails. Leave the input empty for a full refresh.

## Previews

The first preview in a series uses the last stable binary as its reference.
Subsequent previews use the last measured preview of that series. The job
runs the 34 synthetic CLI/MCP fixtures on both packaged Linux x64 executables
on the same runner, three times in alternating order. It stores all six
sets of measurements and compares medians. The full three-platform matrix
and paid trials are reserved for stable releases.

## How to read a decision

Compare each task, platform, scale, output scope and command separately.
Faster tasks cannot offset slower ones. The AI check retains both arms,
including tasks on which the model chose native tools. It gates Bykit-enabled
totals per model and individual tasks. Total tokens include cache reads once.
Uncached input plus output is tracked separately. Neither value is a price.

Missing cases or metrics, fewer samples, lost validation coverage, incorrect
answers and more failed commands block publication without an exception.
Every adverse change is recorded. For stable releases a change classified as
`withinNoise` keeps its original reference so small losses cannot accumulate
unnoticed. The default thresholds below are policy choices, not statistical
confidence intervals. An increase must exceed both floors to block.

| Metric | Relative floor | Absolute floor |
| --- | ---: | ---: |
| Fixed token counts, model token totals, tool calls | 0 | 0 |
| Individual AI task tokens | 5% | 0 |
| Fixture output with hashes, paths, durations or process IDs (history, noisy run, self hook, setup, port) | 2% | 3 tokens |
| Median time and CPU | 10% | 1 ms |
| p90 and p95 time | 25% | 3 ms |
| Peak memory | 5% | 0.25 MB |
| Model wall time | 15% | 1,000 ms |

## One-release exceptions

Prefer fixing the regression and measuring the corrected build. When a
necessary trade-off has been reviewed, add `bench/exceptions/vVERSION.json`
for the exact pair of tags. Copy the case and metric from `losses`. Include
a numeric upper limit, the reason and a concrete repair plan. Reviewers
must assess the justification. Automation checks scope, fields and limits.
An illustrative entry follows.

```json
{
  "tag": "v0.4.33",
  "previous": "v0.4.32",
  "exceptions": [{
    "case": "perf | find literal (400 files, --max 20)",
    "metric": "tokens",
    "maximum": 505,
    "reason": "The new partial-result warning preserves the list of unreadable files.",
    "followUp": "Deduplicate directory prefixes while preserving every affected file."
  }]
}
```

The asset records the original target in `nextRelease`. The next release
in that channel must restore it or improve on it. An unchanged loss cannot
be waived again. Wildcards, unused exceptions and excess losses fail the check.
