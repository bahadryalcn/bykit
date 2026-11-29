# Test runners and linters, bykit 0.2.5

`python bench/compare_rivals.py` runner section, bykit 0.2.5 against RTK 1.2.1 and the plain
tools (tsc 5.9.2, ESLint 9.36, Vitest 5.1.0, pytest, cargo). Tokens: tiktoken `o200k_base`.
"correct" is the share of failures (file, line, test or rule) that the output names.

Times are left out on purpose: another job kept the machine at 87–96 % CPU during this run, so
they are not comparable. Token counts do not depend on load.

| run | arm | total tok | correct |
|---|---|---:|---:|
| pytest, 300 tests, 3 failing | `bykit run -- pytest` | 128 | 100 % |
| | `rtk pytest` | 194 | 100 % |
| | plain `pytest` | 444 | 100 % |
| cargo test, 300 tests, 3 failing | `bykit run -- cargo test` | 141 | 100 % |
| | `rtk cargo test` | 222 | 100 % |
| | plain `cargo test` | 3,000 | 100 % |
| tsc, 40 files, 3 errors | `bykit run -- tsc -p .` | 136 | 100 % |
| | `rtk tsc` | 119 | 100 % |
| | plain `tsc` | 85 | 86 % (no total line when piped) |
| ESLint, 40 files, 2 errors and 1 warning | `bykit run -- eslint src` | 206 | 100 % |
| | `rtk lint` | 53 | 0 % (counts only, no files or rules) |
| | plain `eslint` | 168 | 100 % |
| Vitest, 30 files, 3 failing | `bykit run -- vitest run` | 158 | 100 % |
| | `rtk vitest` | 56 | 0 % (passthrough notice; it could not read Vitest 5.1's report) |
| | plain `vitest` | 727 | 100 % |

Before 0.2.5, `bykit run -- vitest` printed 596 tokens for the same suite (general error
selection); tsc and ESLint also went through the general selection.
