# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.20; commit: 0e04326 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: not found; browser: chrome.exe 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 22.7 | 20.1 | 59.3 | — | 78.1 | 3.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 22.1 | 18.3 | 23.9 | — | 17.9 | 3.8 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 64.5 | 51.9 | 81.6 | 2.9× | 67.0 | 3.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 280 | 270 | 324 | — | 190 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 201 | 162 | 224 | 9.1× | 156 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 22.3 | 19.3 | 40.4 | 1.0× | 40.2 | 3.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 23.5 | 20.1 | 25.1 | — | 17.9 | 4.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 22.7 | 20.2 | 57.9 | — | 13.4 | 4.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 39.9 | 35.5 | 42.3 | — | 24.6 | 2.8 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 39.7 | 37.9 | 42.7 | — | 26.8 | 2.6 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 38.9 | 33.3 | 47.0 | — | 17.9 | 2.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 13.8 | 11.9 | 35.6 | — | 4.5 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 37.1 | 34.1 | 42.3 | — | 22.3 | 2.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 39.6 | 37.7 | 81.0 | — | 29.0 | 2.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| git diff --name-only | 5 | 79 | 84 | — | 9/9 runs | 47.2 | 37.5 | 54.7 | — | 42.4 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | — | 9/9 runs | 91.0 | 78.7 | 104 | — | 75.9 | 2.4 |

#### Change counts (8 files)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 75.6 | 58.6 | 124 | — | 109 | 3.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 55.7 | 44.1 | 99.9 | 0.7× | 64.7 | 2.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 120 | 80.1 | 132 | 1.6× | 87.1 | 2.4 |

#### Unified patch (one changed file)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 104 | 56.6 | 115 | — | 116 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 39.8 | 32.0 | 41.7 | 0.4× | 35.7 | 3.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 151 | 132 | 175 | — | 132 | 3.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 59.9 | 57.5 | 105 | — | 71.4 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 123 | 107 | 152 | — | 80.4 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 128 | 99.8 | 169 | — | 71.4 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 156 | 128 | 166 | — | 109 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 49.7 | 38.3 | 63.3 | — | 37.9 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 68.5 | 63.7 | 77.9 | — | 400 | 5.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 70.8 | 58.6 | 74.0 | — | 377 | 5.9 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 130 | 111 | 176 | — | 504 | 3.8 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,825 | 1,571 | 2,057 | — | 1,634 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,728 | 1,421 | 1,888 | — | 1,562 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 65.1 | 59.2 | 66.6 | 0.9× | 377 | 4.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 25.2 | 19.8 | 27.8 | — | 22.3 | 5.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 26.7 | 22.8 | 28.2 | — | 17.9 | 5.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 44.2 | 40.8 | 53.9 | — | 24.6 | 3.1 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 44.8 | 39.2 | 49.6 | — | 31.2 | 3.3 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 40.2 | 35.3 | 44.4 | — | 15.6 | 2.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 17.2 | 13.2 | 48.6 | — | 11.2 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 45.1 | 38.6 | 56.5 | — | 33.5 | 2.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 43.8 | 40.8 | 97.6 | — | 29.0 | 2.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| git diff --name-only | 5 | 639 | 644 | — | 9/9 runs | 62.4 | 57.6 | 67.4 | — | 80.4 | 12.4 |
| rtk git diff --name-only | 7 | 639 | 646 | — | 9/9 runs | 110 | 103 | 116 | — | 150 | 12.4 |

#### Change counts (60 files)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 188 | 101 | 223 | — | 237 | 13.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 109 | 89.9 | 122 | 0.6× | 154 | 12.4 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 160 | 125 | 185 | 0.9× | 192 | 12.4 |

#### Unified patch (one changed file)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 66.1 | 55.4 | 74.1 | — | 112 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 46.8 | 41.9 | 48.5 | 0.7× | 42.4 | 5.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 156 | 151 | 169 | — | 132 | 5.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 67.5 | 51.8 | 73.9 | — | 64.7 | 5.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 104 | 86.5 | 131 | — | 75.9 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 109 | 96.1 | 131 | — | 98.2 | 5.9 |
| rtk summary | 7 | 131 | 138 | — | 57% | 464 | 411 | 707 | — | 496 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 50.6 | 38.1 | 74.0 | — | 49.1 | 5.8 |

#### Tasks only one side has a command for

**Windows 11 x64, Bykit 0.4.20 at 0e04326, RTK 1.3.0**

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
