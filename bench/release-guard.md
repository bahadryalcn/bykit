# Release benchmark checks

Each release carries a `bykit-vVERSION-benchmarks.json` asset covered by
`SHA256SUMS`. It records the source commit, reference tag, measurements,
losses, decision and fixes due on the next release. The publish job runs
the check before GitHub, npm, Homebrew or registry publication. A failed
comparison leaves a workflow artifact for diagnosis. Missing or invalid
evidence stops publication even if no comparison can be produced.

## v0.4.40

This release accepts calls that agents made and that failed. In 2,500 replies of
Claude on one PC, 6.6% came right after a failed command. `find PATTERN -` now
searches the text from a pipe, `find` has `-v` and `-o`, `read FILE:A-B,C-D` prints
several ranges, and an error about a missing file names the place where it is.
With several patterns, `find -c -e A -e B` also shows the first line that each one
found. In `page`, a page has focus, `--press` takes shortcuts and `--real-click` takes a point.
The fast search and the code of the other measured commands did not change.

It uses the **16-prompt check** again. Terra 6.1 at low effort ran eight tasks
once with Bykit and once without, alternating which arm ran first. All 16
answers were correct and no command failed. The control had no Bykit calls. The
enabled arm made 15, at least one per task.

| Eight tasks | Control | Bykit |
| --- | ---: | ---: |
| Total tokens including cache reads | 311,290 | 282,405 |
| Uncached input plus output | 52,020 | 37,847 |
| Wall time | 80.107 s | 76.470 s |
| Tool calls | 12 | 11 |

Total tokens came out 9.28% fewer, against 8.97% on 0.4.39. The gain comes from
two tasks: trace used 16,292 fewer with one call less, and log 13,424 fewer
because of a shorter result. The other six stayed within 483 tokens of the control.

**The check ran three times,** because the build changed twice before the release.
Every round counts:

| Build | Control | Bykit | Change | Calls |
| --- | ---: | ---: | ---: | ---: |
| First | 311,712 | 283,969 | 8.90% fewer | 12 and 11 |
| Second (`baeeb66`) | 311,487 | 297,681 | 4.43% fewer | 12 and 12 |
| Released code (`e5552e8`) | 311,290 | 282,405 | 9.28% fewer | 12 and 11 |

In the second round the count task took one call more with Bykit (+15,005). The model
had split its two counts into two calls. The new example line does not prevent that,
and one count task cannot show an effect of it, so the better figure of the last round
is no proof of an improvement. One model and one run per task measure neither billing
nor typical savings. The [numeric record](results/ai/0.4.40.quick.json) has every task
of the last round.

The replay of the failed calls is a better measure of the change. Of 27 paths that
were not there, 9 now come with a place to look at. All calls that searched a pipe
work.

**One count changed.** The output of `run` ends with the path of its log. That path
is as long as the name of the user, and the name of the file is random. Both are now
counted with a fixed value, for the candidate and for every earlier release that runs
beside it. The reports of 0.4.39 and before keep their numbers.

**The machine preflight found one slowdown from this release:** reading the text of a
page in a warm browser session on macOS. Bykit now brings the page to the front first,
which is one more request to the browser. The median was 23.8 and 22.5 ms against
19.3 and 16.6 ms for 0.4.38. In seven of eight runs against 0.4.36 to 0.4.39 it took
about 5 ms longer. Reading the console there took 2 to 5 ms longer in the same runs.
Linux and Windows did not show it.

The preflight ran side by side with 0.4.32 to 0.4.39, call by call, at least twice for
each case. 841 measurements over a limit between the reports did not come back
there. Nine did or are inherited. The [nine exceptions](exceptions/v0.4.40.json) keep their
original targets due at the next stable release:

- The warm browser read above.
- First page of a small `find`: 1.5 and 2.6 ms more wall time on macOS than 0.4.35,
  and within 0.8 ms of 0.4.39. CPU time on Windows: 26.1 and 22.2 ms against 21.7 and
  19.4 ms for 0.4.32, with the median wall time within 0.4 ms.
- Peak memory of `json --set-each` on Linux, 0.5 MB above 0.4.35, and of `json --set`
  on macOS, 0.3 MB above 0.4.32. About 0.1 MB of each came since 0.4.39.
- CPU time on Windows of `read --symbol`, of `sql` and of `sql` without a query: 1 to
  4 ms more than an earlier release. Windows counts CPU time in ticks of 15.6 ms.
- CPU time of `read --outline` on Windows, 0.8 to 3.3 ms above 0.4.32. 0.4.39 deferred
  this target too, and the profile that was due is still missing. The guard lets this
  release defer it once more, and no other inherited one.

The large `replace` ran on the reference PC again. The Windows report was made on
a GitHub-hosted runner with Windows Server 2025, as for 0.4.39.

## v0.4.39

This release changes one thing: when Claude Code reads files with `cat`, `sed`,
`grep` and the like, the hook lets the command run and adds one line that names
the Bykit commands. The line rests for the next 19 calls. The code of every
measured command is the same as in 0.4.38.

It uses the **16-prompt check** again. Terra 6.1 at low effort ran eight tasks
once with Bykit and once without, alternating which arm ran first. All 16
answers were correct and no command failed. The control had no Bykit calls. The
enabled arm made 15, at least one per task.

| Eight tasks | Control | Bykit |
| --- | ---: | ---: |
| Total tokens including cache reads | 310,641 | 282,772 |
| Uncached input plus output | 51,769 | 38,115 |
| Wall time | 80.124 s | 74.812 s |
| Tool calls | 12 | 11 |

Total tokens came out 8.97% fewer, against 8.89% on 0.4.38. The gain comes from
two tasks: repair used 14,947 fewer with one call less, and log 13,726 fewer
because of a shorter result. The other six used 15 to 213 tokens **more** than
the control. This is a single round with one model, so it measures neither
billing nor typical savings. It does not show an effect of the change either:
Terra runs in Codex, and the line is for Claude Code. The
[numeric record](results/ai/0.4.39.quick.json) has every task.

A trial hook with the same line ran with Claude Opus 5.6 at low effort on four
small tasks, one run each. In both tasks that went on after the line, Claude used
Bykit from the next command on. An earlier trial refused the first such command
instead, and took 18 replies against 15 without a hook. These runs are too few to
state a saving.

**The machine preflight found no slowdown from this release.** It ran side by
side with 0.4.32 to 0.4.38, call by call, at least twice for each case. 825
measurements over a limit between the reports did not come back there. Three did.
Of the eight targets due from 0.4.38, seven are met or did not come back. The
[four exceptions](exceptions/v0.4.39.json) keep their original targets due at
the next stable release:

- Wall time of `port --kill` on macOS: a median of 15.0 and 13.0 ms against 11.0
  and 11.4 ms for 0.4.38, with a mean about 1 ms higher. 0.4.36 took 15.3 and
  13.7 ms in the same runs.
- CPU time of `read --outline` on Windows: a mean of 11.6 and 5.9 ms against 5.0
  and 4.1 ms for 0.4.32. Windows counts CPU time in ticks of 15.6 ms. The wall
  time was within 0.1 ms.
- The summary of a generic test log: 162 tokens against 160. It ends with the
  random name of its log. The mean of 100 calls was lower than that of 0.4.35 in
  two runs and higher in two, each time by less than one token.
- The digest of a noisy test run: 178 tokens against 173. It ends with the path of
  its log, which is longer on the runner. On one PC, 0.4.38 and 0.4.39 gave the
  same 161 to 164 tokens. This target was inherited. The guard lets this release
  defer it, and no other inherited one.

The large `replace` ran on the reference PC again. The Windows report was made on
a GitHub-hosted runner with Windows Server 2025, as for 0.4.38. The bgrep rows use
bgrep 0.1.9, because its author removed 0.1.7.

## v0.4.38

This release changes one thing: Claude Code's `Explore` and `Plan` subagents,
which start without the user's `CLAUDE.md`, get a short form of the guide with
their first command. The code of every measured command is the same as in 0.4.37.

It uses the **16-prompt check** again. Terra 6.1 at low effort ran eight tasks
once with Bykit and once without, alternating which arm ran first. All 16
answers were correct and no command failed. The control had no Bykit calls. The
enabled arm made 14, at least one per task.

| Eight tasks | Control | Bykit |
| --- | ---: | ---: |
| Total tokens including cache reads | 327,005 | 297,922 |
| Uncached input plus output | 52,022 | 38,538 |
| Wall time | 99.141 s | 95.218 s |
| Tool calls | 13 | 12 |

Total tokens came out 8.89% fewer, against 9.35% in the second round on 0.4.37.
The trace and repair tasks used 16,365 and 14,942 fewer with one call less each,
and the log task 13,954 fewer because of a shorter result. The count task used
**16,092 more**, because the model made a second call. The other four stayed
within 303 tokens of the control. This is a single round with one model, so it
measures neither billing nor typical savings. It does not show an effect of the
change either: Terra runs in Codex, and the change is for Claude Code. One live
`Explore` run received the guide. Its effect on tokens was not measured. The
[numeric record](results/ai/0.4.38.quick.json) has every task.

**The machine preflight found no slowdown from this release.** It ran side by
side with 0.4.32 to 0.4.37, call by call, at least twice for each case. 460
measurements over a limit between the reports did not come back there. Seven did.
Of the six targets due from 0.4.37, five are met or did not come back. The
[eight exceptions](exceptions/v0.4.38.json) keep their original targets due at
the next stable release:

- Peak memory of `run --` on Linux, 9.8 MB against 9.2 and 9.3 MB for 0.4.32, in
  two cases, and of `find --files` on macOS, 5.9 MB against 5.6 MB for 0.4.33.
  Against 0.4.37 the differences were at most 0.3 MB.
- CPU time on Windows of the first page of `find`, 2.8 ms more than 0.4.32, and
  of `read --symbol`, 1.4 to 1.7 ms more than 0.4.33. Windows counts CPU time in
  ticks of 15.6 ms. Against 0.4.37 one run was higher and one lower for both.
- Wall time of four screenshots on Linux: on average 3% more than 0.4.37 over
  four runs of 100 calls, higher in three and lower in one.
- Wall time of a page probe on macOS: 12 to 14% more than 0.4.35 in two short
  runs, and 2% less and equal in two runs of 100 calls.
- The digest of a noisy test run: 175 tokens against 173. It ends with the path of
  its log, which is longer on the runner. This target was inherited. The guard
  lets this release defer it, and no other inherited one.

The large `replace` ran on the reference PC again, in two runs of 100 calls. Its
medians were between 2% lower and 3% higher than those of 0.4.37. The Windows
report was made on a GitHub-hosted runner with Windows Server 2025, as for 0.4.37.

## v0.4.37

This release uses the **16-prompt check** again. Terra 6.1 at low effort ran
eight tasks once with Bykit and once without, alternating which arm ran first.
All 16 answers were correct and no command failed. The control had no Bykit
calls. The enabled arm made 15, at least one per task.

| Eight tasks | Control | Bykit |
| --- | ---: | ---: |
| Total tokens including cache reads | 310,409 | 281,373 |
| Uncached input plus output | 52,417 | 37,366 |
| Wall time | 106.641 s | 114.891 s |
| Tool calls | 12 | 11 |

Total tokens came out 9.35% fewer, against 4.67% in the same check on 0.4.36.
The log task used 13,828 fewer because of a shorter result. The count task used
14,662 fewer because the control made a second call. The other six stayed within
987 tokens of the control. This is a single round with one model, so it measures
neither billing nor typical savings. The PC was busy with other work, so the wall
times say little. The [numeric record](results/ai/0.4.37.quick.json) has every task.

**It was the second round.** The first, on the build of commit `8d13e9d`, came
out 12.34% more with Bykit: 332,022 tokens against 295,557. The short guide for
host applications had lost its lines for counting and SQL, and the model made
one call more in each of three tasks. Commit `6d697ff` puts them back. While
looking for the cause, 28 more prompts ran on development builds. They are not
part of either table. The [first round](results/candidates/0.4.37/8d13e9d/README.md)
is kept with its numbers.

**The machine preflight found no large slowdown.** 0.4.37 ran side by side with
0.4.32 to 0.4.36, call by call, at least twice for each case. 477 measurements
over a limit between the reports did not come back there. Five did, all on
Windows and all small. Three of the four targets due from 0.4.36 are cleared.
The [six exceptions](exceptions/v0.4.37.json) keep their original targets due at
the next stable release:

- CPU time of eight raw patch edits in a row: 75.3 ms against 68.5 ms for 0.4.32,
  in 365 calls each over four runs. The difference of 6.7 ms has a standard error
  of 2.6, so a small increase since 0.4.32, about 0.8 ms per edit, cannot be ruled
  out. Against 0.4.36 it was 0.9 ms with a standard error of 2.5. The same edits
  as a JSON plan did not change.
- CPU time of three short commands, in 400 calls each: a TOML edit with 9.7 ms
  against 8.6 for 0.4.36, `find --count --all` with 17.1 against 16.8 for 0.4.32,
  and a regular expression search with 17.7 against 16.9 for 0.4.36. Windows
  counts CPU time in ticks of 15.6 ms. Median wall times stayed within 0.3 ms
  for the first two.
- The 90th percentile of a YAML edit. It was 0 to 34 ms higher than for 0.4.32 in
  all four runs. These are the calls that wait for the disk. The medians were
  within 0.4 ms.
- The digest of a noisy test run: 175 tokens against 173. It ends with the path of
  its log, which is longer on the runner. This target was inherited. The guard
  lets this release defer it, and no other inherited one.

The large `replace` (4,000 files, 800 changed) ran on the reference PC, because it
does not finish on a hosted runner. In two runs of 100 calls it was faster than
0.4.32 in one and slower in the other. Its medians were 3 to 12% higher than those
of 0.4.36, with CPU time between 4% lower and 3% higher and other work on the disk.
The code of `replace`, `edit`, `json` and `find` did not change since 0.4.36.

The Windows report was made on a GitHub-hosted runner with Windows Server 2025
again. Its times do not compare with those of the reference PC in 0.4.35 and
earlier.

## v0.4.36

This release uses the **16-prompt check** again. Terra 6.1 at low effort ran
eight tasks once with Bykit and once without, alternating which arm ran first.
All 16 answers were correct and no command failed. The control had no Bykit
calls. The enabled arm made nine, at least one per task.

| Eight tasks | Control | Bykit |
| --- | ---: | ---: |
| Total tokens including cache reads | 311,494 | 296,937 |
| Uncached input plus output | 52,181 | 37,671 |
| Wall time | 175.843 s | 179.719 s |
| Tool calls | 12 | 12 |

Total tokens came out 4.67% fewer, against 9.18% in the same check on 0.4.35.
The log task used 14,026 fewer because of a shorter result. The trace task used
16,371 fewer with one call less, and the repair task 15,403 more with one call
more, so the total depends on how many steps the model takes. The other five
stayed within 263 tokens of the control. This is a single round with one model,
so it measures neither billing nor typical savings. The PC was busy with other
work, so the wall times say little. The
[numeric record](results/ai/0.4.36.quick.json) has every task.

**The machine preflight found no confirmed slowdown but one CPU time.** 0.4.36
ran side by side with 0.4.32 to 0.4.35 on GitHub runners, call by call, at least
twice for each case. 661 measurements over a limit between the reports did not
come back there. Of the 180 targets due from 0.4.35, 40 are met, 139 were not
reproduced and one stays open. The [four exceptions](exceptions/v0.4.36.json)
keep their original targets due at the next stable release:

- `find --all` on 40 files, CPU time on Windows: 23.6 ms against 20.6 ms and
  22.2 against 20.0 for 0.4.33, in 100 calls each. Windows counts CPU time in
  ticks of 15.6 ms, so both differences are within one standard error. Wall times
  were within 0.12 ms. This target was inherited. The guard lets this release
  defer it, and no other inherited one.
- The network trace of `page`, listed twice: 169 tokens against 168. It prints
  request durations. Both versions gave the same two counts side by side.
- The digest of a noisy test run: 178 tokens against 173. It ends with the path
  of its log, which is longer on the runner.

The Windows report was made on a GitHub-hosted runner with Windows Server 2025,
because the reference PC was too busy for steady times. Its times do not compare
with those of earlier releases. The disk of that runner is slow to sync, which
`replace` waits for in every file that it changes.

## v0.4.35

This is the third release in a row that uses the **16-prompt check** and
bounded exceptions. The owner approved both for this version only. Terra 6.1
at low effort ran eight tasks once with Bykit and once without, alternating
which arm ran first. All 16 answers were correct. The control had no Bykit
calls and one failed command. The enabled arm made eleven, at least one per
task, and none failed.

| Eight tasks | Control | Bykit |
| --- | ---: | ---: |
| Total tokens including cache reads | 340,041 | 308,822 |
| Uncached input plus output | 57,441 | 42,319 |
| Wall time | 78.579 s | 70.030 s |
| Tool calls | 13 | 12 |

Two tasks made up the difference. The log task used 13,858 fewer tokens
because of a shorter result. The database task used 15,759 fewer, because the
first command of the control failed on its quotes and cost an extra call. The
other six stayed within 1,393 tokens of the control. This is a single round
with one model, so it measures neither billing nor typical savings. The same
check on 0.4.34 found 8.42%, with the repair task in place of the database
task. The [numeric record](results/ai/0.4.35.quick.json) has every task.

**The machine preflight failed.** 95 of 391 cases have a measurement over a
limit that side-by-side runs did not clear, 180 in all. No case lost correct
answers, coverage or samples. Of the 493 targets due from 0.4.34, 423 are met
or were not reproduced and 70 stay open. The
[180 bounded exceptions](exceptions/v0.4.35.json) keep every original target
due at the next stable release.

| Open measurement | Linux | macOS | Windows |
| --- | ---: | ---: | ---: |
| Not repeated side by side, or too few calls | 105 | 41 | 26 |
| Over the limit in both runs | 0 | 0 | 8 |

0.4.35 ran side by side with 0.4.32, 0.4.33 and 0.4.34, call by call for most
commands. The [evidence](results/candidates/0.4.35/174af13/README.md) covers
Windows, the usual commands and searches on Linux and the searches on macOS,
twice each. 523 measurements over a limit between the reports did not come
back there. The remaining Linux and macOS runs were stopped, so a
slowdown in those cases cannot be ruled out.

## v0.4.34

This is the second release in a row that uses the **16-prompt check** and
bounded exceptions. The owner approved both for this version only. Terra 6.1
at low effort ran eight tasks once with Bykit and once without, alternating
which arm ran first. All 16 answers were correct and no command failed. The
control had no Bykit calls. The enabled arm made nine, at least one per task.

| Eight tasks | Control | Bykit |
| --- | ---: | ---: |
| Total tokens including cache reads | 340,263 | 311,619 |
| Uncached input plus output | 56,038 | 42,417 |
| Wall time | 72.796 s | 78.392 s |
| Tool calls | 13 | 12 |

Two tasks made up the difference. The log task used 13,600 fewer tokens
because of a shorter result. Repair used 16,124 fewer, with one tool call
less. The other six stayed within 470 tokens of the control. This is a
single round with one model, so it measures neither billing nor typical
savings. The same check on 0.4.33 found 0.44%. The
[numeric record](results/ai/0.4.34.quick.json) has every task.

**The machine preflight failed.** 253 of 391 cases exceeded at least one limit,
in 493 measurements. 291 of those were targets already due from 0.4.33, and 36
due targets were met. No case lost correct answers, coverage or samples.
The [493 bounded exceptions](exceptions/v0.4.34.json) keep every original
target due at the next stable release.

| Measurement over a limit | Count |
| --- | ---: |
| Median time | 206 |
| CPU time | 124 |
| p90 and p95 time | 114 |
| Peak memory | 30 |
| Tokens, one to four more | 19 |

The two reports come from different days. The
[side-by-side runs](results/candidates/0.4.34/d45fd4d/README.md) of 0.4.33 and
0.4.34 cover 34 of the 391 cases, twice per platform. They found no excess on
Linux and no confirmed slowdown on Windows or macOS. The p95 time of one
macOS search exceeded the limit in both runs and stays open. The other cases
were not repeated side by side, so a slowdown there cannot be ruled out.

## v0.4.33

This release used a **16-prompt check**. Terra 6.1 at low effort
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
was skipped. 0.4.34 to 0.4.36 did the same. The next full comparison retains the last full development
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

## Time, CPU and memory: paired decisions

A release report and the reference report are measured on different days.
In the 0.4.32 to 0.4.33 comparison, most Windows timings over 10% slower
belonged to other tools as much as to Bykit. So for median, p90 and p95 time,
CPU time and peak memory, an excess between reports only asks a question.
A paired measurement on one host answers it.

| Decision | Meaning | Blocks |
| --- | --- | --- |
| `needsPaired` | Preflight: over a limit between reports, not measured side by side yet | yes |
| `unresolved` | Release check: the same, or too little paired data | yes |
| `confirmed` | Over both floors in two independent paired runs | yes |
| `notReproduced` | Two qualifying paired runs, at most one over the floors | no |

A p90 or p95 verdict needs at least 100 observations per executable in each
run, other metrics at least 10. Coverage, sample counts, correct answers,
failed commands, tool calls and missing cases are decided from the reports as
before. Model wall time cannot be paired and also stays as before.

Token counts are decided from the reports too, with one exception since
0.4.35. `bykit run --`, `shot`, `serve` and, since 0.4.37, the network trace of
`page` print a random log name, a port, a temporary path or request durations,
so the same executable differs by a few tokens between two runs. For these
commands an excess asks for paired runs like a time does.
It is `confirmed` if the average count over at least 10 calls per executable
is higher by half a token or more in both runs. That limit is stricter than
one token in a report, and no other token count gets this treatment.

Each case is compared with the release that set its reference value, shown as
`since`. That is usually the previous release. A value kept from noise or from
a `notReproduced` result, and an accepted target in `nextRelease`, keep their
original release, so paired runs for them use that older executable. This
stops small losses from accumulating. An accepted target whose excess is
confirmed is `overdue`. The 0.4.33 targets refer to v0.4.32.

Run each harness twice, with the published executable of the reference release
and the measured candidate, on the platform of the flagged cases.

```powershell
python bench/paired_run.py fixtures --reference "$old" --candidate target/release/bykit.exe --reference-tag v0.4.33 --tag v0.4.34 --output bench/results/paired/v0.4.34/windows-fixtures-1.json
python bench/paired_run.py usual --reference "$old" --candidate target/release/bykit.exe --reference-tag v0.4.33 --tag v0.4.34 --output bench/results/paired/v0.4.34/windows-usual-1.json -- --browser "$chrome" --new-modes
```

Since 0.4.35 one pass can cover every earlier release that set a target.
`--references` names them and writes one file for each, with the tag added to
the name. For usual tools, agent tools and the extra suites the executable then
changes at every call, so load on the host reaches all of them alike. The
order turns around every round. A case stops after 100 rounds, or after four
minutes once it has 12. `BYKIT_BENCH_SECONDS` changes that time, and
`BYKIT_BENCH_ROUNDS` asks for a number of rounds whatever the time and the lower
counts of the slow tasks.

**Refresh benchmarks** does this for Linux, macOS and Windows in the job
`interleaved`, with the same build that the reports use. `bench/interleaved.py`
splits it into parts. A part with an open p90 target takes 100 rounds, the others
stop a command after two minutes. Download the Windows executable from the
`build-windows` artifact for the local Windows reports and pass its digest to
`refresh-windows.ps1 -ExpectedSha256`. The large replace of Windows (`windows-replace`, over 90 minutes on a hosted runner)
is not part of the job. Measure it on the reference PC with the same executable, with
`BYKIT_BENCH_ROUNDS=100` for its p90, or name it on the spot against one release. To measure one platform again, dispatch the workflow on
the branch with `platform`. Each run makes its own build, so all files of a platform
must come from the same build. To measure parts of a run again, for example one that
ran out of time, dispatch with `build_run` (that run's id) and `parts`:

```sh
gh workflow run refresh-benchmarks.yml --ref BRANCH -f platform=windows -f build_run=RUN_ID -f parts='fixtures|shot'
```

It takes the builds of that run, checks that the runtime sources are the same, and
numbers the new files 3 and 4. For a p90 that was over its limit without 100 rounds,
name a part on the spot, such as `-f parts='macos-probe=agents:probe,network:small'`,
and the releases it is compared with, `-f references='v0.4.34 v0.4.35'`. Fetch the paired files and see the open targets with:

```sh
python bench/collect_paired.py RUN_ID --previous target/bykit-v0.4.35-benchmarks.json
```

```powershell
python bench/paired_run.py usual --candidate target/release/bykit.exe --tag v0.4.35 --references v0.4.32="$old32" v0.4.33="$old33" v0.4.34="$old34" --output bench/results/paired/v0.4.35/windows-usual-1.json -- --browser "$chrome" --new-modes
```

| Cases | Harness | Arguments after `--` |
| --- | --- | --- |
| `perf \|` | `fixtures` | none |
| `session \|` | `sessions` | `--browser PATH` |
| Usual tools, Agent tools | `usual`, `agents` | as in `refresh-windows.ps1`, `--only` to narrow |
| bgrep, tokf, Specialized, Playwright | `extra` | the mode of `compare_extra.py`, with `--suite` |
| Log summary | `log` | none |

Blocks alternate which executable runs first. The default four blocks give
100 or more observations where the harness takes `--runs`. Session and log
harnesses fix their own counts, so raise `--blocks` if a tail needs more.
Commit the files under `bench/results/paired/TAG/`. The guard and the release
job read them from there, or name them with `--paired`. It rejects another
candidate digest, changed runtime sources, runs that did not alternate and
copied runs. The process-startup row has no per-run samples, so an excess in
it stays `unresolved` until it has a reviewed exception or a new measurement.

The report also shows how many Bykit and other-tool medians in the same two
reports rose over 10% (`rivalDrift`). It is context. Nothing is subtracted.

## Check a suspected machine effect

`--preflight --paired-binaries OLD NEW` with the two stable version numbers
and a separate output file repeats the 34 synthetic CLI/MCP fixtures on both
executables on one host, three alternating times each. The report includes all
six samples, both digests and per-fixture medians. It is a quick diagnostic,
not paired evidence: it never decides a stable release case.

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

`classification` counts each case once, under its worst decision.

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
An exception can cover a `confirmed` or `unresolved` excess, never an
`overdue` one. v0.4.34 and v0.4.35 may defer any `overdue` target, and v0.4.36 one CPU time. Its limit applies to the value in the release report. An
exception for a case that paired runs did not reproduce is unused and fails.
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
be waived again, except in v0.4.34 and v0.4.35, where the owner allowed it each time, and for one CPU time in v0.4.36. Wildcards, unused exceptions and excess losses fail the check.
