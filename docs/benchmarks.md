# Bykit 0.3.5 benchmarks

Measured on Windows 11 x64 on 5 December 2026 with the official [Bykit 0.3.5](https://github.com/bahadryalcn/bykit/releases/tag/v0.3.5) binary, [RTK OSS 1.3.0](https://github.com/rtk-ai/rtk/releases/tag/v1.3.0), [agent-browser 0.45.0](https://github.com/vercel-labs/agent-browser/releases/tag/v0.45.0), ripgrep 16.0.0, Git 2.56.1 and Python 3.12.10. Tokens are the command plus stdout and stderr, counted with `tiktoken` `o200k_base`.

| Task | Baseline | Baseline tokens | Bykit tokens | Baseline median | Bykit median |
| --- | --- | ---: | ---: | ---: | ---: |
| Summarize a log from 5,000 test cases with three failures | `python fake_test.py` | 108,044 | 760 | 50.8 ms | 116 ms |
| List all 205 declarations in a TypeScript file | `rtk read src/engine.ts` | 72,301 | 4,446 | 31.1 ms | 24.8 ms |
| Find all 1,600 matches in a repo | `rg -n useTranslation .` | 41,738 | 31,557 | 62.0 ms | 65.7 ms |
| Read the `scripts` object from `package.json` | `rtk json package.json` | 703 | 65 | 27.0 ms | 10.5 ms |
| Capture one element in two themes and two widths | `agent-browser batch` | 311 | 187 | 1,338 ms | 1,249 ms |
| Name 60 changed files | `git diff --stat` | 972 | 1,068 | 72.4 ms | 101 ms |

CLI commands ran 15 times after two warmups, with execution order rotated. The screenshot commands each ran five times after one warmup, using Microsoft Edge 158.0.4370.45. Every run produced four new files with valid PNG signatures.

All published CLI rows returned every fact the respective fixture checks. The RTK `read` and `json` commands produce full-file views. The test-log row includes all three failure names, messages and the failure count. `bykit run` also saves a full log to disk. Token counts and wall time vary with the workload.

## Reproduce

With Python 3.12+, `tiktoken`, the named binaries and an installed Chromium browser, run from the repository root:

```powershell
python bench/compare_rivals.py --scale large --runs 15 --warmup 2 --bykit PATH_TO_BYKIT --rtk PATH_TO_RTK --agent-browser PATH_TO_AGENT_BROWSER --browser PATH_TO_BROWSER --out results.md --json results.json
```

The benchmark generates its fixtures in temporary directories. See the [benchmark setup](../bench/README.md) and [historical results](../bench/results/README.md) for additional workloads and platforms.
