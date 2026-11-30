# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.3.0; commit: 6ddb747 + uncommitted changes; rg: ripgrep 15.1.0 (rev af60c2de9d); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; rtk: rtk 1.2.1; agent-browser: agent-browser 0.45.0; browser: chromium-bench Chromium 156.0.8078.114 built on Debian GNU/Linux 13 (trixie)
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 5.5 | 5.1 | 7.3 | 1.0× |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 5.6 | 4.7 | 7.9 | — |
| rtk rg -n | 8 | 1,858 | 1,866 | +19% | 100% | 15.0 | 13.9 | 18.3 | 2.7× |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +238% | 0% | 55.8 | 47.3 | 68.1 | 9.9× |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +19% | 100% | 16.7 | 14.7 | 18.6 | 3.0× |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +19% | 100% | 5.8 | 4.7 | 6.6 | 1.0× |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | base | 100% | 6.7 | 5.1 | 8.6 | — |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 6.0 | 5.2 | 8.7 | 0.9× |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -20% | 22% | 10.6 | 9.2 | 16.3 | 1.6× |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1306% | 0% | 12.4 | 8.8 | 16.0 | 1.9× |
| rtk read (default) | 7 | 12,154 | 12,161 | +1463% | 100% | 10.1 | 8.1 | 13.6 | 1.5× |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 2.6 | 1.7 | 3.5 | — |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 10.5 | 9.3 | 13.0 | 4.1× |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 10.7 | 8.3 | 13.9 | 4.2× |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 7.5 | 7.4 | 8.6 | — |
| rtk git diff | 4 | 2,372 | 2,376 | +1550% | 100% files named | 17.0 | 13.7 | 20.6 | 2.3× |
| rtk git status ¹ | 4 | 90 | 94 | -35% | 100% files named | 15.5 | 13.9 | 17.2 | 2.1× |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +0% | 100% files named | 3.0 | 2.7 | 4.3 | 0.4× |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 675 | 683 | base | 100% | 21.0 | 19.1 | 25.5 | — |
| rtk test | 7 | 118 | 125 | -82% | 14% | 24.0 | 22.3 | 26.6 | 1.1× |
| rtk err | 7 | 4,507 | 4,514 | +561% | 57% | 26.2 | 21.7 | 28.7 | 1.2× |
| rtk summary | 7 | 111 | 118 | -83% | 57% | 29.6 | 25.7 | 31.7 | 1.4× |
| raw output | 4 | 6,035 | 6,039 | +784% | 100% | 9.5 | 8.3 | 11.2 | 0.5× |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 17.0 | 14.9 | 19.9 | 1.0× |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 16.9 | 14.2 | 18.9 | — |
| rtk rg -n | 8 | 4,720 | 4,728 | -85% | 12% | 45.2 | 39.9 | 48.7 | 2.7× |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -83% | 0% | 138 | 120 | 153 | 8.2× |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -85% | 12% | 94.2 | 87.5 | 98.9 | 5.6× |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +21% | 100% | 22.5 | 18.3 | 25.0 | 1.3× |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | -74% | 18% | 6.0 | 5.5 | 7.8 | 1.0× |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 6.0 | 5.3 | 7.7 | — |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -93% | 0% | 9.8 | 9.1 | 12.1 | 1.6× |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1373% | 0% | 10.9 | 9.2 | 13.4 | 1.8× |
| rtk read (default) | 7 | 72,294 | 72,301 | +1526% | 100% | 8.7 | 7.8 | 10.9 | 1.4× |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 1.9 | 1.6 | 2.9 | — |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.6 | 7.4 | 12.8 | 4.6× |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 9.5 | 7.9 | 12.8 | 5.0× |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 13.4 | 12.4 | 18.1 | — |
| rtk git diff | 4 | 7,929 | 7,933 | +643% | 100% files named | 30.3 | 28.3 | 33.0 | 2.3× |
| rtk git status ¹ | 4 | 702 | 706 | -34% | 100% files named | 28.7 | 25.7 | 30.9 | 2.1× |
| git diff --stat (no wrapper) | 4 | 968 | 972 | -9% | 100% files named | 8.8 | 8.2 | 11.5 | 0.7× |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 739 | 747 | base | 100% | 24.0 | 21.7 | 29.8 | — |
| rtk test | 7 | 127 | 134 | -82% | 14% | 27.6 | 24.3 | 30.0 | 1.2× |
| rtk err | 7 | 82,504 | 82,511 | +10946% | 57% | 33.7 | 31.0 | 38.6 | 1.4× |
| rtk summary | 7 | 121 | 128 | -83% | 57% | 184 | 170 | 197 | 7.7× |
| raw output | 4 | 108,039 | 108,043 | +14364% | 100% | 11.5 | 10.1 | 13.6 | 0.5× |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 109 | 117 | base | 100% | 355 | 335 | 367 | — |
| rtk pytest | 3 | 191 | 194 | +66% | 100% | 371 | 340 | 398 | 1.0× |
| raw pytest | 4 | 389 | 393 | +236% | 100% | 373 | 309 | 384 | 1.0× |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 124 | 130 | base | 100% | 73.9 | 59.3 | 76.7 | — |
| rtk cargo test | 4 | 214 | 218 | +68% | 100% | 65.7 | 54.7 | 67.5 | 0.9× |
| raw cargo test | 2 | 2,994 | 2,996 | +2205% | 100% | 44.8 | 38.9 | 48.9 | 0.6× |

#### TypeScript: tsc on 40 files, 3 errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 108 | 117 | base | 100% | 876 | 841 | 920 | — |
| rtk tsc | 7 | 112 | 119 | +2% | 100% | 851 | 811 | 866 | 1.0× |
| raw tsc | 5 | 77 | 82 | -30% | 100% | 826 | 806 | 870 | 0.9× |

#### ESLint on 40 files, 2 errors and 1 warning

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 104 | 110 | base | 100% | 213 | 196 | 222 | — |
| rtk lint eslint | 5 | 111 | 116 | +5% | 100% | 197 | 188 | 211 | 0.9× |
| raw eslint | 2 | 124 | 126 | +15% | 100% | 192 | 177 | 197 | 0.9× |

#### Vitest: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 141 | 148 | base | 100% | 565 | 510 | 593 | — |
| rtk vitest ¹ | 5 | 41 | 46 | -69% | 0% | 560 | 517 | 570 | 1.0× |
| raw vitest | 3 | 710 | 713 | +382% | 100% | 564 | 523 | 605 | 1.0× |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 149 | 155 | base | 100% | 1,088 | 933 | 1,262 | — |
| rtk npm test | 4 | 551 | 555 | +258% | 100% | 1,064 | 955 | 1,130 | 1.0× |
| rtk test npm test | 5 | 107 | 112 | -28% | 57% | 1,050 | 929 | 1,216 | 1.0× |
| rtk jest | 3 | 1,306 | 1,309 | +745% | 100% | 978 | 811 | 1,019 | 0.9× |
| raw npm test | 2 | 563 | 565 | +265% | 100% | 1,005 | 942 | 1,115 | 0.9× |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both tools drive `chromium-bench`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | base | 4/4 PNGs | 645 | 603 | 656 | — |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | +45% | 4/4 PNGs | 1,098 | 1,067 | 1,118 | 1.7× |
| agent-browser batch (1 call) | 119 | 140 | 259 | +49% | 4/4 PNGs | 699 | 664 | 704 | 1.1× |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 394 | 374 | 410 | — |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 469 | 415 | 473 | 1.2× |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 810 | 758 | 819 | 2.1× |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 580 | 542 | 607 | 1.5× |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 140 | 139 | 140 | 0.4× |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 369 | 312 | 377 | — |
| agent-browser (4 calls) | 32 | 160 | 192 | +14% | 100% | 648 | 614 | 712 | 1.8× |
| agent-browser batch (1 call) | 34 | 154 | 188 | +12% | 100% | 547 | 527 | 567 | 1.5× |

#### Accessibility tree of the whole page

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 365 | 308 | 378 | — |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 653 | 632 | 660 | 1.8× |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 557 | 526 | 562 | 1.5× |

#### Accessibility tree of one form

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 331 | 326 | 393 | — |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 660 | 657 | 679 | 2.0× |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 550 | 539 | 559 | 1.7× |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 37.4 | 13.8 |
| console | 32.1 | 14.5 |
| screenshot #card | 68.4 | 50.7 |

#### Tasks only one side has a command for

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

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
