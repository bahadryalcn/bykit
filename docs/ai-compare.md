# Local model comparison

`bench/ai_compare.py` measures a model solving a task. Use `bench/mcp_routing.py`
separately to measure serialized MCP metadata and individual tool responses.

Run the offline checks first.

```sh
python -m unittest bench/test_ai_compare.py
```

The live runner needs a logged-in Codex CLI with `debug prompt-input`, Node with
`--permission` and `--test-isolation=none`, and the Python benchmark dependencies.
Each `--live` invocation spends quota on one fresh prompt. Choose a new output
path each time. Keep local reports private because command strings can include
absolute paths. For example, start with three lookup trials.

```sh
python bench/ai_compare.py --live --task lookup --codex "$CODEX_EXE" --output raw-lookup.json
python bench/ai_compare.py --live --task lookup --codex "$CODEX_EXE" --binary "$BASE_BYKIT" --output base-lookup.json
python bench/ai_compare.py --live --task lookup --codex "$CODEX_EXE" --binary "$NEW_BYKIT" --output new-lookup.json
```

Repeat with `trace` and `repair`. Use the same model and effort for every arm.
The Codex runner defaults to `--model gpt-6.1-terra --effort medium`.
For a low-effort run, pass `--effort low` to every invocation, including the
control. Keep each model and effort in a separate output directory.
The model chooses its own commands. The runner builds the same synthetic project
for each invocation, strips Bykit from PATH, disables hooks and user configuration
and verifies the common prompt has no Bykit reference. A temporary Codex home
inside the existing profile uses a short-lived hard link to the existing login
when file authentication is present. No login is copied into the task directory.
Both arms share the same JSON output instructions and, on Windows, a PowerShell
quoting tip. Each enabled arm gets its own CLI binary on PATH and its owner
hint. The binary lives outside the project so it cannot affect search scope.

On Windows the SQL scenario stages the installed CPython runtime and sqlite3.exe
in the trial state directory for both arms. Both must pass an in-memory query
before the timed run. The benchmark does not modify profile permissions.
Use a standard CPython installation with the standard library and DLLs, plus
sqlite3.exe on PATH. Staging takes place before starting the client timer.

For a Windows Antigravity trial with a logged-in CLI use
`python bench/ai_antigravity.py --live --model gemini-4-neon-low --effort low --task sql --output raw-sql.json`.
Use `gemini-helium-low` for Helium. Add `--binary PATH` for an enabled arm.
The private GEMINI.md supplies the same hints. The runner checks the reported
model, sums the usage steps and adds separately reported cache reads once.
It keeps tool steps for inspection. `correct` requires bare JSON. The separate
`contentCorrect` field also accepts one Markdown fence around otherwise correct
JSON. Both require the same file checks. Keep the extra trial data private.

Compare a complete set from the directory containing the nine JSON files, with
the repository's `bench` directory on `PYTHONPATH`.

```python
import json
from pathlib import Path
from ai_compare import PROMPTS, compare

arms = {
    arm: [json.loads(Path(f"{arm}-{task}.json").read_text(encoding="utf8"))
          for task in PROMPTS]
    for arm in ("raw", "base", "new")
}
report = compare(arms)
print(report["allCorrect"], report["totals"])
```

Check the actual command and exit-code lists, including failed attempts. For
repair, confirm a successful model-initiated test run as well as the independent
visible and hidden checks. Keep unsuccessful trials. Disclose any changes in
prompts, guidance, sandbox or fixtures. The total adds input and output once.
Cached input is already inside input. Tool call events, shell commands and
recorded Bykit invocations are distinct counts. None measures model turns or
billed cost. Elapsed seconds include CLI and sandbox startup. On Windows every
trial sets TEMP, TMP and TMPDIR to an empty scratch directory outside the fixture.
Preparing a shared temp folder can dominate a restricted process's first command.
Keep the sandbox enabled. Compare records with the same `tempPolicy`.

`timing.wallMs` measures the CLI invocation. `firstCommandMs` is the arrival time of
the first shell start event relative to launch. `shellWindowMs` takes the union of
observed command intervals including tool transport and sandbox setup.
`outsideShellMs` includes startup, model and network waits, edits and final output.
Both durations are null if a start or end event is missing. `bykitCallMs` lists
internal elapsed milliseconds in the order of `bykitCalls`. These can overlap and
exclude process launch. Keep them separate from end-to-end wall time.

A single matched
set is a diagnostic sample. Repeat in alternating order before inferring a trend.

## Eight tasks with paired controls

The expanded suite keeps the original lookup, call tracing and two-file repair
prompts. It adds a three-file lookup, a named function, two repository counts,
log triage and an SQLite aggregation. All eight use the same synthetic project.
The extra tasks are read-only and their expected answers are checked against the
generated files by the offline tests.

Run this from the repository root in PowerShell with a native Codex executable
in `$env:CODEX_EXE`. Each task runs twice per arm, for **32 live prompts**.
The order alternates within each round and reverses for the next round.

```powershell
$out = "target/ai-compare/paired-" + (Get-Date -Format yyyyMMdd-HHmmss)
New-Item -ItemType Directory -Path $out -ErrorAction Stop | Out-Null
Copy-Item -LiteralPath target/release/bykit.exe -Destination "$out/bykit.exe" -ErrorAction Stop
$tasks = 'lookup','trace','repair','files','symbol','count','log','sql'
foreach ($round in 1,2) {
    for ($i = 0; $i -lt $tasks.Count; $i++) {
        $task = $tasks[$i]
        $order = if (($i + $round) % 2) { 'raw','new' } else { 'new','raw' }
        foreach ($arm in $order) {
            $extra = @()
            if ($arm -eq 'new') { $extra = @('--binary', "$out/bykit.exe") }
            python bench/ai_compare.py --live --codex $env:CODEX_EXE --task $task @extra --output "$out/$round-$arm-$task.json"
            if ($LASTEXITCODE) { throw "Incomplete trial $round-$arm-$task" }
        }
    }
}
python -c "import sys,json; sys.path.insert(0,'bench'); from ai_compare import compare_rounds; report=compare_rounds(sys.argv[1]); json.dump(report,open(sys.argv[1]+'/summary.json','x'),indent=2)" $out
```

`compare_rounds` reports totals by task, round and arm. Divide by the corresponding
`trials` count for per-prompt averages. `trialsUsingBykit` counts prompts with a
recorded Bykit invocation. Check the command list for the actual route, including
any retries. A tool launched through `bykit run` can do its own work in Python or
another CLI. Keep those calls and cases where the model skipped Bykit in the
enabled arm. Two rounds reveal some variation and are insufficient to establish
long-term savings.

## Long sessions

The eight tasks above finish in one or two tool calls, so they cannot show or
refute savings over a long session. `bench/ai_long.py` is a separate, opt-in
suite. It does not change the eight tasks, their records or the release check.

It generates a sixteen-module order platform (about 200 files, 236 KB) and runs
six tasks on it: `repair` (four defects across modules), `migrate` (an API
change across call sites), `regression` (find the commit in Git history and fix
it), `config` (effective values through layered settings), `triage` (a noisy
failing test run with three causes) and `audit` (write handlers without a
permission check). The tasks are designed for roughly 15 to 40 tool calls.
In the one
round on [Claude](benchmarks.md#longer-tasks-on-claude) the models needed 2 to 15.

The harness grades each trial with its own checks: behaviour compared with a
correct copy of the project, the test suite, protected files and, for the two
questions, the exact answer. A model's claim of success counts for nothing.
`python -m unittest bench/test_ai_long.py` proves offline that a reference
solution passes and that untouched and plausible wrong work fails.

A dry run is the default and prints the number of paid prompts and the plan.

```sh
python bench/ai_long.py --output target/ai-long/pilot --rounds 1 --model gpt-6.1-terra   # 12 prompts
python bench/ai_long.py --output target/ai-long/full                                     # 240 prompts
```

Only `--live` spends quota, and it needs `--model`, `--rounds` and `--binary`
spelled out. Gemini models use the Antigravity CLI on Windows and `claude-*`
models use Claude Code (see below).

```powershell
python bench/ai_long.py --output target/ai-long/full --live --rounds 10 `
    --model gpt-6.1-terra --model gpt-6.3-astra `
    --binary target/release/bykit.exe --codex "$env:CODEX_EXE"
python bench/ai_long.py --output target/ai-long/full --report
python bench/ai_long.py --output target/ai-long/full --report --save record.json   # counters only
```

Each pair runs back to back and the starting arm alternates. Run the same
command again to resume. A completed trial is never repeated, whatever its
answer. A failed or interrupted attempt stays on disk, counts as incorrect in
that arm and is tried again on resume. Its token use is unknown and is not in
the totals. Three failures in a row stop the run. The models, rounds, tasks and
executable are fixed per directory. Keep the directory private.

`--report` gives, per model and arm, total tokens with cache reads counted
once, uncached input plus output, a weighted figure, tool calls, failures and
correct answers, then paired differences per task. The weighted figure assumes
a cached input token costs 0.1 and an output token 4 uncached input tokens
(`--cached-weight`, `--output-weight`). That is an assumption, not a price.
Each change comes with a 95% interval from a paired bootstrap that resamples
pairs within each task (fixed seed).

`claim.allowed` is true only if every model saves at least 5% of total tokens
in aggregate, the interval excludes zero, correctness is no lower, no pair is
missing, all six tasks ran with at least five pairs each and Bykit was called
in at least half of the prompts of its arm.
Otherwise the report lists why not. A one-round pilot can never allow a claim.

## Claude Code runner

`bench/ai_claude.py` runs one `claude -p` process per trial with the logged-in
native Claude Code. The long suite sends `claude-*` models to it, and it also
runs the short tasks on its own. It was verified on Windows with Claude Code
2.1.354.

```powershell
python bench/ai_long.py --output target/ai-long/haiku --live --rounds 10 `
    --model claude-haiku-5-5 --binary target/release/bykit.exe
python bench/ai_claude.py --live --task lookup --output raw-lookup.json
```

Both arms get the same command line:

```
claude -p --model M --effort E --output-format stream-json --verbose
  --include-partial-messages --safe-mode --setting-sources ""
  --strict-mcp-config --disable-slash-commands --no-session-persistence
  --no-chrome --restricted --tools Bash,PowerShell,Read,Edit,Write,Glob,Grep
  --allowedTools Bash,PowerShell --permission-mode acceptEdits
  --permission-prompts none --add-dir STATE --append-system-prompt GUIDANCE
```

The enabled arm differs only by the binary first on PATH and its owner hint in
`GUIDANCE`. `CLAUDE*`, `ANTHROPIC*` and similar variables of the calling shell
are dropped, except the ones that locate a login. `HOME` is an empty directory,
so shell startup files are not read. There are no web tools and no subagent
tool. A trial is rejected if its `init` event lists another tool, an MCP server,
a skill, a slash command, a memory path, a plugin that does not ship inside
Claude Code, or anything naming Bykit, and if a control tool call names it.

With `--installed` the enabled arm has what a user has after `bykit setup
--global`: the `CLAUDE.md` block and the `PreToolUse` hook. The binary under
test writes those files into an empty home, and the runner passes them on with
`--settings` and the state directory's `CLAUDE.md`. A binary whose setup also
registers the MCP server gets it through `--mcp-config`.
Both arms then run without `--safe-mode` and with `ToolSearch`. `--restricted`
still ignores the settings of the user and the project. `bykitCalls` leaves the
hook out. `hookOutcomes` counts what it did. For `gpt-*` models `--installed`
gives the `AGENTS.md` text that setup writes instead of the shorter host hint.
Their hook, which each user has to trust first, and MCP entry stay out.

Containment on Windows is weaker than in the Codex runner:

- Read, Edit, Write, Glob and Grep are limited to the fixture and the state
  directory (`--restricted`). **Shell commands are not sandboxed.** They can read
  and write anywhere the account can, and they can use the network. Only the
  guidance asks the model not to.
- Claude Code itself keeps shell snapshots and large tool outputs under
  `~/.claude` while a trial runs, and removes them afterwards. It may also
  refresh the stored login.
- Organization-managed settings and their hooks cannot be switched off.
- `rg.exe` is used if it is on PATH. Otherwise the Bash tool has the `rg`
  bundled with Claude Code and PowerShell has none, in both arms. The record
  says which.

Token fields: `cached_input_tokens` is cache reads only, `uncachedInput` is
input plus cache writes (also kept as `cache_creation_input_tokens`), and
`input_tokens` is all three. Each API message is counted once from the partial
stream events and must equal the `result` usage. Side-model requests are what
`modelUsage` reports beyond that. They are part of the totals and listed in
`sideUsage`. The provider caches the shared prompt prefix across trials, so the
split between cache writes and reads depends on which trial ran first. `total`
is not affected, but `uncachedPlusOutput` and `weighted` are. The alternating
arm order spreads this over both arms.

The raw stream is kept next to each record as `*.stream.jsonl`, also for failed
attempts. Keep the directory private. `python -m unittest
bench/test_ai_claude.py` checks the runner offline against a fake `claude`.

