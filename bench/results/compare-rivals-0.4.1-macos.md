# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 27.0.1; machine: arm64; logical CPUs: 18; bykit: bykit 0.4.1; commit: unknown; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.54.0; python: 3.14.4; node: v26.8.1; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 10.0 | 8.8 | 11.2 | 1.0× | 23.9 | 7.5 |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 9.7 | 8.7 | 11.1 | — | 23.6 | 7.5 |
| rtk rg -n | 8 | 1,858 | 1,866 | +19% | 100% | 17.3 | 15.6 | 18.0 | 1.8× | 26.4 | 12.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +238% | 0% | 31.5 | 29.3 | 32.9 | 3.3× | 28.1 | 13.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +19% | 100% | 26.3 | 25.1 | 27.5 | 2.7× | 23.5 | 12.2 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +19% | 100% | 10.4 | 9.0 | 11.7 | 1.1× | 19.7 | 6.5 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | base | 100% | 10.6 | 9.7 | 11.4 | — | 8.2 | 8.9 |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 10.5 | 9.5 | 11.4 | 1.0× | 8.1 | 8.9 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -20% | 22% | 9.1 | 8.4 | 10.0 | 0.9× | 6.6 | 12.2 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1306% | 0% | 9.1 | 8.0 | 10.3 | 0.9× | 6.5 | 12.3 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1463% | 100% | 8.7 | 7.7 | 9.4 | 0.8× | 6.1 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 5.5 | 4.8 | 6.1 | — | 3.3 | 4.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.2 | 7.2 | 9.6 | 1.5× | 5.9 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 7.9 | 7.5 | 9.1 | 1.4× | 5.8 | 11.0 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 18.9 | 17.2 | 19.1 | — | 20.2 | 8.9 |
| rtk git diff | 4 | 2,372 | 2,376 | +1550% | 100% files named | 22.3 | 20.8 | 23.9 | 1.2× | 19.2 | 11.8 |
| rtk git status ¹ | 4 | 90 | 94 | -35% | 100% files named | 23.2 | 21.4 | 25.3 | 1.2× | 20.0 | 11.2 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +0% | 100% files named | 9.7 | 8.9 | 10.6 | 0.5× | 7.3 | 8.2 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 702 | 710 | base | 100% | 38.2 | 36.2 | 38.4 | — | 31.0 | 14.3 |
| rtk test | 7 | 118 | 125 | -82% | 14% | 30.8 | 29.5 | 32.8 | 0.8× | 27.1 | 14.3 |
| rtk err | 7 | 4,507 | 4,514 | +536% | 57% | 31.9 | 29.8 | 35.8 | 0.8× | 29.1 | 14.3 |
| rtk summary | 7 | 120 | 127 | -82% | 57% | 43.9 | 41.5 | 47.1 | 1.1× | 40.5 | 14.3 |
| raw output | 4 | 6,035 | 6,039 | +751% | 100% | 23.7 | 22.7 | 26.5 | 0.6× | 20.9 | 14.4 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 42.7 | 41.3 | 43.5 | 1.0× | 424 | 8.8 |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 41.7 | 41.4 | 42.4 | — | 428 | 8.6 |
| rtk rg -n | 8 | 4,720 | 4,728 | -85% | 12% | 53.7 | 52.0 | 54.9 | 1.3× | 393 | 13.8 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -83% | 0% | 151 | 149 | 157 | 3.6× | 164 | 18.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -85% | 12% | 126 | 121 | 167 | 3.0× | 128 | 13.5 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +21% | 100% | 42.1 | 40.6 | 42.7 | 1.0× | 378 | 6.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | -74% | 18% | 11.8 | 11.4 | 12.3 | 1.0× | 9.7 | 9.2 |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 11.7 | 11.2 | 12.8 | — | 9.7 | 9.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -93% | 0% | 8.9 | 8.4 | 10.2 | 0.8× | 6.7 | 12.8 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1373% | 0% | 9.2 | 8.9 | 10.4 | 0.8× | 6.8 | 13.0 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1526% | 100% | 8.1 | 7.5 | 9.7 | 0.7× | 5.8 | 11.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 5.4 | 4.8 | 5.8 | — | 3.2 | 4.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.1 | 7.3 | 9.0 | 1.5× | 5.8 | 11.1 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 8.2 | 7.3 | 9.3 | 1.5× | 5.7 | 11.0 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 37.7 | 35.7 | 42.8 | — | 196 | 10.1 |
| rtk git diff | 4 | 7,929 | 7,933 | +643% | 100% files named | 35.8 | 33.6 | 37.1 | 0.9× | 69.8 | 12.1 |
| rtk git status ¹ | 4 | 702 | 706 | -34% | 100% files named | 47.9 | 45.9 | 51.1 | 1.3× | 83.0 | 11.2 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | -9% | 100% files named | 15.6 | 14.9 | 16.8 | 0.4× | 32.2 | 9.6 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 764 | 772 | base | 100% | 41.1 | 39.0 | 46.9 | — | 35.6 | 14.4 |
| rtk test | 7 | 127 | 134 | -83% | 14% | 35.8 | 33.5 | 38.4 | 0.9× | 31.9 | 14.4 |
| rtk err | 7 | 82,504 | 82,511 | +10588% | 57% | 39.2 | 37.2 | 41.4 | 1.0× | 39.4 | 14.4 |
| rtk summary | 7 | 130 | 137 | -82% | 57% | 244 | 237 | 246 | 5.9× | 239 | 14.4 |
| raw output | 4 | 108,039 | 108,043 | +13895% | 100% | 26.4 | 24.7 | 28.1 | 0.6× | 22.8 | 14.5 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 134 | 142 | base | 100% | 340 | 325 | 347 | — | 333 | 49.7 |
| rtk pytest | 3 | 191 | 194 | +37% | 100% | 320 | 310 | 325 | 0.9× | 315 | 49.1 |
| raw pytest | 4 | 416 | 420 | +196% | 100% | 322 | 312 | 326 | 0.9× | 316 | 49.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 150 | 156 | base | 100% | 53.4 | 49.4 | 54.1 | — | 47.6 | 20.9 |
| rtk cargo test | 4 | 216 | 220 | +41% | 100% | 41.8 | 38.2 | 42.7 | 0.8× | 41.7 | 20.8 |
| raw cargo test | 2 | 3,034 | 3,036 | +1846% | 100% | 32.8 | 31.0 | 35.9 | 0.6× | 31.9 | 20.9 |

#### TypeScript: tsc on 40 files, 3 errors

**macOS, Apple M5 Pro**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 134 | 143 | base | 100% | 440 | 438 | 442 | — | 919 | 205.6 |
| rtk tsc | 7 | 112 | 119 | -17% | 100% | 431 | 424 | 434 | 1.0× | 911 | 205.3 |
| raw tsc | 5 | 77 | 82 | -43% | 100% | 423 | 414 | 428 | 1.0× | 908 | 206.5 |

#### ESLint on 40 files, 2 errors and 1 warning

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 131 | 137 | base | 100% | 169 | 165 | 169 | — | 200 | 82.2 |
| rtk lint eslint | 5 | 109 | 114 | -17% | 100% | 156 | 150 | 157 | 0.9× | 189 | 81.6 |
| raw eslint | 2 | 202 | 204 | +49% | 100% | 148 | 145 | 149 | 0.9× | 183 | 81.0 |

#### Vitest: 30 test files, 3 failing

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 166 | 173 | base | 100% | 570 | 529 | 585 | — | 4,340 | 107.7 |
| rtk vitest ¹ | 5 | 67 | 72 | -58% | 0% | 555 | 496 | 564 | 1.0× | 4,293 | 106.8 |
| raw vitest | 3 | 740 | 743 | +329% | 100% | 545 | 520 | 574 | 1.0× | 4,313 | 107.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macOS, Apple M5 Pro**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 175 | 181 | base | 100% | 826 | 783 | 836 | — | 6,511 | 90.8 |
| rtk npm test | 4 | 551 | 555 | +207% | 100% | 800 | 731 | 832 | 1.0× | 6,470 | 90.8 |
| rtk test npm test | 5 | 109 | 114 | -37% | 57% | 830 | 716 | 869 | 1.0× | 6,486 | 90.9 |
| rtk jest | 3 | 1,699 | 1,702 | +840% | 100% | 750 | 663 | 773 | 0.9× | 6,523 | 90.9 |
| raw npm test | 2 | 563 | 565 | +212% | 100% | 832 | 764 | 848 | 1.0× | 6,523 | 90.5 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macOS, Apple M5 Pro**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 156 | 198 | base | 4/4 PNGs | 709 | 632 | 712 | — | 658 | 202.7 |
| agent-browser (12 calls) ¹ | 113 | 236 | 349 | +76% | 4/4 PNGs | 846 | 816 | 863 | 1.2× | 60.6 | 7.5 |
| agent-browser batch (1 call) | 119 | 236 | 355 | +79% | 4/4 PNGs | 785 | 755 | 801 | 1.1× | 7.9 | 8.1 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 453 | 445 | 462 | — | 596 | 200.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 573 | 522 | 580 | 1.3× | 40.5 | 5.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 669 | 654 | 677 | 1.5× | 33.6 | 7.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 630 | 562 | 634 | 1.4× | 6.7 | 7.9 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 116 | 114 | 116 | 0.3× | 6.1 | 7.6 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 432 | 416 | 439 | — | 594 | 201.0 |
| agent-browser (4 calls) | 32 | 157 | 189 | +12% | 100% | 651 | 643 | 653 | 1.5× | 23.6 | 7.5 |
| agent-browser batch (1 call) | 34 | 158 | 192 | +14% | 100% | 632 | 578 | 639 | 1.5× | 6.8 | 8.0 |

#### Accessibility tree of the whole page

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 438 | 403 | 472 | — | 593 | 204.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 668 | 642 | 668 | 1.5× | 22.8 | 7.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 624 | 609 | 634 | 1.4× | 6.5 | 7.9 |

#### Accessibility tree of one form

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 446 | 421 | 507 | — | 630 | 203.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 672 | 647 | 674 | 1.5× | 25.6 | 7.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 644 | 615 | 648 | 1.4× | 6.9 | 8.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macOS, Apple M5 Pro**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 8.3 | 16.0 |
| console | 7.2 | 15.9 |
| screenshot #card | 38.4 | 63.9 |

#### Tasks only one side has a command for

**macOS, Apple M5 Pro**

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
