# bykit vs RTK and agent-browser: speed and tokens

- bykit 0.2.3 (commit `314236b + uncommitted changes`); rtk 1.2.1; agent-browser 0.45.0; ripgrep 15.1.0-cursor5 (rev c3e3c2f7ec); browser `C:\Program Files\Google\Chrome\Application\chrome.exe`
- Windows 11, 32 logical CPUs; tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 36.2 | 32.1 | 39.1 | 1.0× |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 36.1 | 30.9 | 39.8 | — |
| rtk rg -n | 8 | 2,026 | 2,034 | +30% | 100% | 77.4 | 65.2 | 84.7 | 2.1× |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +238% | 0% | 175 | 162 | 213 | 4.9× |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +29% | 100% | 34.7 | 31.3 | 73.9 | 1.0× |

¹ rtk grep -rn: runs grep, which does not read .gitignore, so node_modules hits are included

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | base | 100% | 31.5 | 27.5 | 71.1 | — |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 32.1 | 28.6 | 68.1 | 1.0× |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -20% | 22% | 44.2 | 39.6 | 55.1 | 1.4× |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1306% | 0% | 42.6 | 36.8 | 85.5 | 1.4× |
| rtk read (default) | 7 | 12,154 | 12,161 | +1463% | 100% | 41.8 | 38.2 | 47.1 | 1.3× |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 24.7 | 18.0 | 27.5 | — |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 40.5 | 37.4 | 48.2 | 1.6× |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 43.2 | 36.2 | 45.5 | 1.7× |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 127 | 106 | 161 | — |
| rtk git diff | 4 | 2,372 | 2,376 | +1550% | 100% files named | 162 | 143 | 205 | 1.3× |
| rtk git status ¹ | 4 | 90 | 94 | -35% | 100% files named | 127 | 116 | 150 | 1.0× |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +0% | 100% files named | 54.5 | 50.2 | 58.5 | 0.4× |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 686 | 694 | base | 100% | 120 | 99.2 | 154 | — |
| rtk test | 7 | 118 | 125 | -82% | 14% | 101 | 97.4 | 107 | 0.8× |
| rtk err | 7 | 4,507 | 4,514 | +550% | 57% | 101 | 95.5 | 123 | 0.8× |
| rtk summary | 7 | 121 | 128 | -82% | 57% | 137 | 135 | 172 | 1.1× |
| raw output | 4 | 6,036 | 6,040 | +770% | 100% | 52.4 | 45.1 | 55.9 | 0.4× |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 139 | 123 | 160 | 1.0× |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 142 | 117 | 151 | — |
| rtk rg -n | 8 | 5,054 | 5,062 | -84% | 12% | 165 | 142 | 173 | 1.2× |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -83% | 0% | 1,177 | 1,086 | 1,264 | 8.3× |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +32% | 100% | 111 | 100 | 118 | 0.8× |

¹ rtk grep -rn: runs grep, which does not read .gitignore, so node_modules hits are included

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | -74% | 18% | 31.4 | 28.8 | 44.5 | 0.9× |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 33.1 | 31.2 | 68.7 | — |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -93% | 0% | 45.3 | 36.5 | 78.2 | 1.4× |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1373% | 0% | 44.2 | 39.3 | 49.3 | 1.3× |
| rtk read (default) | 7 | 72,294 | 72,301 | +1526% | 100% | 44.9 | 40.8 | 83.6 | 1.4× |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 27.8 | 23.0 | 65.9 | — |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 44.5 | 39.5 | 86.0 | 1.6× |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 43.6 | 39.1 | 84.1 | 1.6× |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 158 | 136 | 192 | — |
| rtk git diff | 4 | 7,929 | 7,933 | +643% | 100% files named | 211 | 192 | 228 | 1.3× |
| rtk git status ¹ | 4 | 702 | 706 | -34% | 100% files named | 147 | 137 | 195 | 0.9× |
| git diff --stat (no wrapper) | 4 | 968 | 972 | -9% | 100% files named | 80.2 | 74.6 | 86.8 | 0.5× |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 751 | 759 | base | 100% | 121 | 107 | 163 | — |
| rtk test | 7 | 127 | 134 | -82% | 14% | 103 | 92.7 | 131 | 0.8× |
| rtk err | 7 | 82,504 | 82,511 | +10771% | 57% | 103 | 98.7 | 145 | 0.8× |
| rtk summary | 7 | 131 | 138 | -82% | 57% | 437 | 410 | 456 | 3.6× |
| raw output | 4 | 108,040 | 108,044 | +14135% | 100% | 52.7 | 47.4 | 56.4 | 0.4× |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 330 | 338 | base | 100% | 1,380 | 1,263 | 1,413 | — |
| rtk pytest | 3 | 191 | 194 | -43% | 100% | 1,386 | 1,262 | 1,459 | 1.0× |
| raw pytest | 4 | 439 | 443 | +31% | 100% | 1,290 | 1,170 | 1,350 | 0.9× |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 405 | 411 | base | 100% | 206 | 196 | 217 | — |
| rtk cargo test | 4 | 218 | 222 | -46% | 100% | 194 | 185 | 217 | 0.9× |
| raw cargo test | 2 | 2,998 | 3,000 | +630% | 100% | 139 | 127 | 177 | 0.7× |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `chrome.exe`.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 213 | 255 | base | 4/4 PNGs | 1,947 | 1,712 | 1,970 | — |
| agent-browser (12 calls) ¹ | 113 | 244 | 357 | +40% | 4/4 PNGs | 2,660 | 2,140 | 2,752 | 1.4× |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 1,430 | 1,276 | 1,453 | — |
| agent-browser (6 calls) | 36 | 112 | 148 | +64% | 100% | 2,053 | 1,776 | 2,446 | 1.4× |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 165 | 155 | 179 | 0.1× |

¹ agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### agent-browser per-call latency once the page is open (daemon warm)

| call | median ms |
|---|---:|
| get text body | 37.6 |
| screenshot #card | 75.6 |
| console | 37.5 |

#### bykit tasks with no RTK or agent-browser equivalent

| task | bykit | RTK | agent-browser |
|---|---|---|---|
| exact multi-file edits, all or nothing, EOL/BOM kept | `edit` | — | — |
| rename across files | `replace --apply` | — | — |
| one declaration by name | `read --symbol Class.method` | — | — |
| one JSON/YAML/TOML key, JSON edits | `json FILE a.b`, `--set` | — | — |
| locale files: missing keys, which files hold a key, add a key to N files | `json --missing-in/--has/--set-each` | — | — |
| read-only SQLite query, tables with row counts | `sql` | — | — |
| who holds a port, free it | `port N --kill` | — | — |
| static fixture server | `serve DIR` | — | — |
| PNG inspect / compare / crop | `shot a.png --compare/--crop` | — | — |

| task | RTK | bykit |
|---|---|---|
| 100+ tool-specific filters: npm/pnpm, tsc, eslint, docker, kubectl, aws, gh, … | `rtk <tool>` | generic `run -- CMD` only |
| rewrites the agent's shell commands automatically through a hook | `rtk init -g` | — (`bykit init` adds guidance to AGENTS.md / CLAUDE.md) |
| token savings history | `rtk gain` | `bykit stats` (calls and failures, no token estimate) |

| task | agent-browser | bykit |
|---|---|---|
| multi-step interaction kept in one live browser (fill, type, drag, tabs, auth state) | session daemon | — |
| accessibility snapshot with element refs | `snapshot -i` | — |
| network, traces, web vitals, PDF, recording | various | — |

bykit's `page` and `shot` start a fresh browser per call (no session state between calls).
