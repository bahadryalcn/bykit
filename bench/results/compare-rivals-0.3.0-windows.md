# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.3.0; commit: 6ddb747 + uncommitted changes; rg: ripgrep 15.1.0-cursor5 (rev c3e3c2f7ec); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; rtk: rtk 1.2.1; agent-browser: agent-browser 0.45.0; browser: msedge.exe 158.0.4370.45
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 26.9 | 22.9 | 39.9 | 1.0× |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 27.4 | 20.8 | 43.1 | — |
| rtk rg -n | 8 | 2,026 | 2,034 | +30% | 100% | 61.6 | 50.0 | 73.9 | 2.2× |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +238% | 0% | 153 | 137 | 187 | 5.6× |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +19% | 100% | 136 | 114 | 163 | 5.0× |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +29% | 100% | 27.8 | 25.5 | 30.2 | 1.0× |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | base | 100% | 23.7 | 18.7 | 26.0 | — |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 21.4 | 18.3 | 24.6 | 0.9× |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -20% | 22% | 35.5 | 29.4 | 40.8 | 1.5× |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1306% | 0% | 35.6 | 29.5 | 40.0 | 1.5× |
| rtk read (default) | 7 | 12,154 | 12,161 | +1463% | 100% | 34.0 | 31.3 | 42.4 | 1.4× |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 16.5 | 13.1 | 18.7 | — |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 32.5 | 29.6 | 36.4 | 2.0× |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 33.4 | 29.1 | 36.9 | 2.0× |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 86.0 | 70.5 | 161 | — |
| rtk git diff | 4 | 2,372 | 2,376 | +1550% | 100% files named | 145 | 107 | 290 | 1.7× |
| rtk git status ¹ | 4 | 90 | 94 | -35% | 100% files named | 123 | 92.6 | 192 | 1.4× |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +0% | 100% files named | 50.1 | 38.7 | 85.7 | 0.6× |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 687 | 695 | base | 100% | 108 | 81.4 | 122 | — |
| rtk test | 7 | 118 | 125 | -82% | 14% | 92.0 | 81.1 | 110 | 0.9× |
| rtk err | 7 | 4,507 | 4,514 | +549% | 57% | 90.8 | 75.1 | 108 | 0.8× |
| rtk summary | 7 | 121 | 128 | -82% | 57% | 137 | 111 | 150 | 1.3× |
| raw output | 4 | 6,036 | 6,040 | +769% | 100% | 44.5 | 38.8 | 51.6 | 0.4× |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 55.8 | 47.5 | 71.7 | 1.0× |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 54.8 | 48.8 | 61.5 | — |
| rtk rg -n | 8 | 5,054 | 5,062 | -84% | 12% | 124 | 114 | 138 | 2.3× |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -83% | 0% | 971 | 876 | 1,061 | 17.7× |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -85% | 12% | 938 | 835 | 1,016 | 17.1× |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +32% | 100% | 80.5 | 67.8 | 90.6 | 1.5× |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | -74% | 18% | 21.2 | 18.4 | 26.3 | 1.0× |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 20.8 | 16.4 | 24.0 | — |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -93% | 0% | 32.0 | 26.1 | 36.7 | 1.5× |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1373% | 0% | 32.8 | 26.7 | 42.1 | 1.6× |
| rtk read (default) | 7 | 72,294 | 72,301 | +1526% | 100% | 30.4 | 25.7 | 38.5 | 1.5× |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 14.5 | 11.6 | 18.2 | — |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 30.2 | 23.8 | 37.6 | 2.1× |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 29.5 | 23.4 | 36.0 | 2.0× |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 95.9 | 81.5 | 103 | — |
| rtk git diff | 4 | 7,929 | 7,933 | +643% | 100% files named | 157 | 142 | 196 | 1.6× |
| rtk git status ¹ | 4 | 702 | 706 | -34% | 100% files named | 107 | 96.4 | 121 | 1.1× |
| git diff --stat (no wrapper) | 4 | 968 | 972 | -9% | 100% files named | 59.6 | 49.1 | 68.4 | 0.6× |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 751 | 759 | base | 100% | 91.4 | 86.7 | 102 | — |
| rtk test | 7 | 127 | 134 | -82% | 14% | 80.3 | 69.1 | 94.1 | 0.9× |
| rtk err | 7 | 82,504 | 82,511 | +10771% | 57% | 86.3 | 79.2 | 94.8 | 0.9× |
| rtk summary | 7 | 131 | 138 | -82% | 57% | 414 | 366 | 440 | 4.5× |
| raw output | 4 | 108,040 | 108,044 | +14135% | 100% | 40.6 | 36.5 | 46.7 | 0.4× |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 121 | 129 | base | 100% | 1,050 | 950 | 1,110 | — |
| rtk pytest | 3 | 191 | 194 | +50% | 100% | 974 | 949 | 1,023 | 0.9× |
| raw pytest | 4 | 439 | 443 | +243% | 100% | 967 | 925 | 1,000 | 0.9× |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 134 | 140 | base | 100% | 226 | 183 | 228 | — |
| rtk cargo test | 4 | 214 | 218 | +56% | 100% | 190 | 177 | 192 | 0.8× |
| raw cargo test | 2 | 2,998 | 3,000 | +2043% | 100% | 150 | 137 | 160 | 0.7× |

#### TypeScript: tsc on 40 files, 3 errors

**Windows 11, bare metal**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 120 | 129 | base | 100% | 697 | 667 | 705 | — |
| rtk tsc | 7 | 112 | 119 | -8% | 100% | 685 | 657 | 706 | 1.0× |
| raw tsc | 5 | 80 | 85 | -34% | 100% | 625 | 603 | 653 | 0.9× |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 119 | 125 | base | 100% | 481 | 439 | 523 | — |
| rtk lint eslint | 5 | 110 | 115 | -8% | 100% | 473 | 439 | 485 | 1.0× |
| raw eslint | 2 | 163 | 165 | +32% | 100% | 418 | 404 | 430 | 0.9× |

#### Vitest: 30 test files, 3 failing

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 153 | 160 | base | 100% | 968 | 921 | 1,012 | — |
| rtk vitest ¹ | 5 | 51 | 56 | -65% | 0% | 956 | 911 | 968 | 1.0× |
| raw vitest | 3 | 720 | 723 | +352% | 100% | 905 | 887 | 929 | 0.9× |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows 11, bare metal**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 161 | 167 | base | 100% | 2,004 | 1,942 | 2,122 | — |
| rtk npm test | 4 | 546 | 550 | +229% | 100% | 1,996 | 1,956 | 2,099 | 1.0× |
| rtk test npm test | 5 | 109 | 114 | -32% | 57% | 2,043 | 1,880 | 2,184 | 1.0× |
| rtk jest | 3 | 3,652 | 3,655 | +2089% | 100% | 1,745 | 1,571 | 1,761 | 0.9× |
| raw npm test | 2 | 558 | 560 | +235% | 100% | 1,970 | 1,855 | 1,996 | 1.0× |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows 11, bare metal**

5 timed runs after 1 warmup; both tools drive `msedge.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | base | 4/4 PNGs | 1,040 | 995 | 1,122 | — |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | +59% | 4/4 PNGs | 1,344 | 1,316 | 1,421 | 1.3× |
| agent-browser batch (1 call) | 119 | 180 | 299 | +62% | 4/4 PNGs | 1,198 | 1,122 | 1,269 | 1.2× |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 771 | 707 | 773 | — |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 908 | 848 | 1,001 | 1.2× |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 1,196 | 1,144 | 1,247 | 1.6× |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 1,091 | 851 | 1,119 | 1.4× |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 143 | 135 | 144 | 0.2× |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 779 | 726 | 780 | — |
| agent-browser (4 calls) | 32 | 158 | 190 | +13% | 100% | 985 | 925 | 1,021 | 1.3× |
| agent-browser batch (1 call) | 34 | 158 | 192 | +14% | 100% | 871 | 840 | 916 | 1.1× |

#### Accessibility tree of the whole page

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 719 | 692 | 753 | — |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 974 | 959 | 974 | 1.4× |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 915 | 829 | 926 | 1.3× |

#### Accessibility tree of one form

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 862 | 810 | 877 | — |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 987 | 908 | 1,019 | 1.1× |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 930 | 885 | 951 | 1.1× |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows 11, bare metal**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 25.4 | 25.3 |
| console | 22.3 | 25.3 |
| screenshot #card | 42.9 | 44.2 |

#### Tasks only one side has a command for

**Windows 11, bare metal**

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
| filters for 100+ tools: npm/pnpm, tsc, eslint, docker, kubectl, aws, gh, … | `run -- CMD`: summaries for some test runners, linters and builds (list in README.md), a generic digest for the rest | `rtk <tool>` | — |
| rewrites the agent's shell commands automatically through a hook | — (`bykit init` adds guidance to AGENTS.md / CLAUDE.md) | `rtk init -g` | — |
| token savings history | — (`bykit stats` counts calls and failures) | `rtk gain` | — |
| several steps in one browser call | one `page` call: actions in the order given, then every output asked for | — | `batch`, in any order (measured above) |
| a browser kept open between calls | `page --session` | — | session daemon, the default |
| element references for later clicks | — | — | `snapshot` |
| mocked requests, HAR files | — | — | `network` |
| traces, web vitals, PDF, recording | — | — | various |

bykit's `shot` and `page` start a fresh browser per call unless `--session NAME` is given.
