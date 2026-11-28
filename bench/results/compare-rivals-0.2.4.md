# bykit vs RTK and agent-browser: speed and tokens

- bykit 0.2.4 (commit `16359ee`); rtk 1.2.1; agent-browser 0.45.0; ripgrep 15.1.0-cursor5 (rev c3e3c2f7ec); browser `C:\Program Files\Google\Chrome\Application\chrome.exe`
- Windows 11, 32 logical CPUs; tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 47.0 | 37.5 | 71.8 | 1.0× |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 47.3 | 41.1 | 84.3 | — |
| rtk rg -n | 8 | 2,026 | 2,034 | +30% | 100% | 95.6 | 75.0 | 174 | 2.0× |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +238% | 0% | 212 | 186 | 296 | 4.5× |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +29% | 100% | 46.5 | 30.5 | 70.6 | 1.0× |

¹ rtk grep -rn: runs grep, which does not read .gitignore, so node_modules hits are included

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | base | 100% | 38.7 | 28.5 | 49.8 | — |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 40.4 | 33.1 | 67.0 | 1.0× |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -20% | 22% | 50.3 | 37.0 | 77.1 | 1.3× |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1306% | 0% | 52.2 | 37.8 | 61.6 | 1.3× |
| rtk read (default) | 7 | 12,154 | 12,161 | +1463% | 100% | 49.8 | 41.6 | 88.5 | 1.3× |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 31.1 | 25.0 | 39.1 | — |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 49.0 | 40.0 | 56.6 | 1.6× |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 49.3 | 39.6 | 61.9 | 1.6× |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 179 | 146 | 213 | — |
| rtk git diff | 4 | 2,372 | 2,376 | +1550% | 100% files named | 180 | 171 | 214 | 1.0× |
| rtk git status ¹ | 4 | 90 | 94 | -35% | 100% files named | 161 | 140 | 200 | 0.9× |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +0% | 100% files named | 66.1 | 61.5 | 113 | 0.4× |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 687 | 695 | base | 100% | 158 | 132 | 238 | — |
| rtk test | 7 | 118 | 125 | -82% | 14% | 130 | 99.3 | 255 | 0.8× |
| rtk err | 7 | 4,507 | 4,514 | +549% | 57% | 135 | 121 | 176 | 0.9× |
| rtk summary | 7 | 121 | 128 | -82% | 57% | 183 | 142 | 288 | 1.2× |
| raw output | 4 | 6,036 | 6,040 | +769% | 100% | 75.0 | 56.5 | 121 | 0.5× |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 156 | 139 | 185 | 1.0× |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 157 | 139 | 184 | — |
| rtk rg -n | 8 | 5,054 | 5,062 | -84% | 12% | 183 | 165 | 213 | 1.2× |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -83% | 0% | 1,519 | 1,168 | 1,607 | 9.7× |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +32% | 100% | 127 | 116 | 147 | 0.8× |

¹ rtk grep -rn: runs grep, which does not read .gitignore, so node_modules hits are included

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | -74% | 18% | 46.0 | 37.1 | 64.5 | 1.1× |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 40.5 | 27.7 | 61.5 | — |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -93% | 0% | 53.8 | 48.1 | 67.3 | 1.3× |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1373% | 0% | 54.6 | 42.2 | 97.8 | 1.3× |
| rtk read (default) | 7 | 72,294 | 72,301 | +1526% | 100% | 51.8 | 45.8 | 113 | 1.3× |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 36.9 | 22.1 | 47.4 | — |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 48.7 | 37.7 | 63.4 | 1.3× |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 46.5 | 40.1 | 58.6 | 1.3× |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 201 | 169 | 241 | — |
| rtk git diff | 4 | 7,929 | 7,933 | +643% | 100% files named | 273 | 213 | 361 | 1.4× |
| rtk git status ¹ | 4 | 702 | 706 | -34% | 100% files named | 166 | 146 | 210 | 0.8× |
| git diff --stat (no wrapper) | 4 | 968 | 972 | -9% | 100% files named | 91.5 | 79.6 | 136 | 0.5× |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 751 | 759 | base | 100% | 169 | 146 | 216 | — |
| rtk test | 7 | 127 | 134 | -82% | 14% | 135 | 120 | 215 | 0.8× |
| rtk err | 7 | 82,504 | 82,511 | +10771% | 57% | 141 | 111 | 197 | 0.8× |
| rtk summary | 7 | 131 | 138 | -82% | 57% | 475 | 411 | 603 | 2.8× |
| raw output | 4 | 108,040 | 108,044 | +14135% | 100% | 73.4 | 61.9 | 102 | 0.4× |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 121 | 129 | base | 100% | 2,034 | 1,486 | 2,100 | — |
| rtk pytest | 3 | 190 | 193 | +50% | 100% | 2,060 | 1,558 | 2,283 | 1.0× |
| raw pytest | 4 | 441 | 445 | +245% | 100% | 1,941 | 1,542 | 2,033 | 1.0× |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 135 | 141 | base | 100% | 365 | 283 | 391 | — |
| rtk cargo test | 4 | 216 | 220 | +56% | 100% | 372 | 245 | 409 | 1.0× |
| raw cargo test | 2 | 2,998 | 3,000 | +2028% | 100% | 247 | 200 | 318 | 0.7× |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `chrome.exe`.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 221 | 263 | base | 4/4 PNGs | 2,768 | 2,691 | 3,077 | — |
| agent-browser (12 calls) ¹ | 113 | 252 | 365 | +39% | 4/4 PNGs | 2,422 | 2,331 | 2,538 | 0.9× |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 2,153 | 2,021 | 2,165 | — |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 805 | 776 | 828 | 0.4× |
| agent-browser (6 calls) | 36 | 112 | 148 | +64% | 100% | 1,978 | 1,911 | 2,120 | 0.9× |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 163 | 154 | 165 | 0.1× |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

| call | agent-browser median ms | bykit page --session median ms |
|---|---:|---:|
| get text body | 40.5 | 68.5 |
| screenshot #card | 65.5 | — (`shot` has no session mode) |
| console | 44.2 | 60.2 |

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
| 100+ tool-specific filters: npm/pnpm, tsc, eslint, docker, kubectl, aws, gh, … | `rtk <tool>` | `run -- CMD`: pytest and cargo test summaries, generic elsewhere |
| rewrites the agent's shell commands automatically through a hook | `rtk init -g` | — (`bykit init` adds guidance to AGENTS.md / CLAUDE.md) |
| token savings history | `rtk gain` | `bykit stats` (calls and failures, no token estimate) |

| task | agent-browser | bykit |
|---|---|---|
| multi-step interaction kept in one live browser (fill, type, drag, tabs, auth state) | session daemon | `page --session`: click, `--eval`, text and console on one kept tab; no fill/type/drag commands, one tab |
| accessibility snapshot with element refs | `snapshot -i` | — |
| network, traces, web vitals, PDF, recording | various | — |

bykit's `shot` starts a fresh browser per call; so does `page` unless `--session NAME` is given.

Note (added after the run): this table text was corrected by hand after the run; the script now prints it.
