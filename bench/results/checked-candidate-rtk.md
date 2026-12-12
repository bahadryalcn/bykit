# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.21; commit: 4517c08 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: not found; browser: chrome.exe 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 18.4 | 14.8 | 20.8 | — | 31.2 | 2.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 17.2 | 15.4 | 19.5 | — | 33.5 | 3.3 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 39.3 | 34.2 | 43.7 | 2.3× | 60.3 | 3.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 128 | 122 | 134 | — | 112 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 112 | 107 | 117 | 6.5× | 103 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 16.6 | 14.2 | 17.0 | 1.0× | 6.7 | 3.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 16.3 | 14.6 | 18.9 | — | 13.4 | 4.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 15.4 | 14.5 | 16.0 | — | 13.4 | 4.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 21.6 | 20.0 | 21.9 | — | 24.6 | 2.6 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 21.5 | 20.9 | 22.4 | — | 17.9 | 2.6 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 20.5 | 19.3 | 23.4 | — | 17.9 | 2.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 8.3 | 7.4 | 8.8 | — | 2.2 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 19.8 | 18.6 | 22.3 | — | 13.4 | 2.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 21.4 | 20.0 | 22.1 | — | 26.8 | 2.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 40.9 | 39.9 | 44.6 | — | 40.2 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 31.2 | 29.7 | 35.4 | 0.8× | 20.1 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 54.2 | 52.3 | 55.6 | 1.3× | 49.1 | 2.4 |

#### Change counts (8 files)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 46.9 | 41.8 | 89.6 | — | 80.4 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 36.1 | 32.8 | 37.8 | 0.8× | 42.4 | 2.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 58.8 | 55.4 | 62.1 | 1.3× | 49.1 | 2.4 |

#### Unified patch (one changed file)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 41.5 | 37.2 | 44.2 | — | 71.4 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 26.1 | 24.8 | 28.4 | 0.6× | 22.3 | 3.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 120 | 84.2 | 126 | — | 103 | 3.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 146 | 154 | — | 100% | 39.5 | 37.5 | 41.8 | — | 42.4 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 54.5 | 52.8 | 57.3 | — | 55.8 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 56.0 | 51.9 | 62.8 | — | 62.5 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 88.0 | 62.0 | 90.6 | — | 84.8 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 28.6 | 26.5 | 30.1 | — | 22.3 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 48.1 | 46.1 | 51.4 | — | 295 | 5.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 43.7 | 41.9 | 44.0 | — | 319 | 8.8 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 74.9 | 71.7 | 82.1 | — | 362 | 4.0 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 939 | 909 | 945 | — | 911 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 901 | 873 | 921 | — | 864 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 44.9 | 43.0 | 48.7 | 1.0× | 261 | 4.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 17.6 | 16.9 | 20.7 | — | 15.6 | 5.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 17.3 | 15.8 | 18.4 | — | 13.4 | 5.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 21.8 | 20.9 | 23.1 | — | 15.6 | 3.2 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 22.1 | 21.4 | 22.6 | — | 17.9 | 3.3 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 20.6 | 19.2 | 21.6 | — | 13.4 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 9.3 | 8.9 | 10.0 | — | 2.2 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 22.0 | 21.5 | 22.7 | — | 11.2 | 2.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 22.2 | 20.7 | 23.3 | — | 15.6 | 2.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 54.4 | 47.5 | 54.7 | — | 93.8 | 12.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 42.4 | 38.1 | 47.2 | 0.8× | 82.6 | 12.4 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 67.0 | 62.9 | 70.8 | 1.2× | 116 | 12.4 |

#### Change counts (60 files)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 67.3 | 63.3 | 71.9 | — | 123 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 51.5 | 50.5 | 54.7 | 0.8× | 87.1 | 12.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 75.4 | 73.1 | 80.4 | 1.1× | 91.5 | 12.4 |

#### Unified patch (one changed file)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 39.4 | 35.6 | 83.0 | — | 71.4 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 26.9 | 26.3 | 29.8 | 0.7× | 15.6 | 5.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 84.2 | 80.6 | 86.2 | — | 71.4 | 5.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows 11 x64, local preview, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 42.2 | 40.5 | 44.5 | — | 42.4 | 5.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 55.7 | 55.0 | 56.6 | — | 40.2 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 61.9 | 57.6 | 62.4 | — | 62.5 | 5.8 |
| rtk summary | 7 | 131 | 138 | — | 57% | 369 | 343 | 390 | — | 359 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 29.0 | 28.3 | 29.9 | — | 31.2 | 5.8 |

#### Tasks only one side has a command for

**Windows 11 x64, local preview, RTK 1.3.0**

From each tool's help, not measured; — = no command for it.

| task | bykit | RTK | agent-browser |
|---|---|---|---|
| exact multi-file edits, all or nothing, EOL/BOM kept | `edit` | — | — |
| rename across files | `replace --apply` | — | — |
| one declaration by name | `read --symbol Class.method` | — | — |
| one JSON/YAML/TOML key, edits of one value | `json FILE a.b`, `--set` (YAML/TOML edits: see compare.py) | `rtk json` prints the whole JSON file (measured above) | — |
| locale files: missing keys, which files hold a key, add a key to N files | `json --missing-in/--has/--set-each` | — | — |
| read-only SQLite query, tables with row counts | `sql` | — | — |
| who holds a port, free it | `port N --kill` | — | — |
| static fixture server | `serve DIR` | — | — |
| compare a screenshot with an older one | `shot a.png --compare` | — | `diff screenshot --baseline` |
| inspect or crop a PNG file | `shot a.png`, `--crop` | — | — |
| filters for 100+ tools: npm/pnpm, tsc, eslint, docker, kubectl, aws, gh, … | `run -- CMD`: summaries for selected runners, linters and builds, plus a generic digest | `rtk <tool>` | — |
| rewrites the agent's shell commands automatically through a hook | `bykit hook install` (opt-in Claude Code Bash hook) | `rtk init -g` | — |
| token savings history | — (`bykit stats` counts calls and failures) | `rtk gain` | — |
| several steps in one browser call | one `page` call: actions in the order given, then every output asked for | — | `batch`, in any order (measured above) |
| a browser kept open between calls | `page --session` | — | session daemon, the default |
| element references for later clicks | `page --session … --a11y` and `--click-ref` | — | `snapshot` |
| mocked requests, HAR files | — | — | `network` |
| traces, web vitals, PDF, recording | — | — | various |

bykit's `shot` and `page` start a fresh browser per call unless `--session NAME` is given.
