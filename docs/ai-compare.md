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
