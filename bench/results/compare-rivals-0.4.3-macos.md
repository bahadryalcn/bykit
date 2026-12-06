# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 27.0.1; machine: arm64; logical CPUs: 18; bykit: bykit 0.4.3; commit: unknown; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.54.0; python: 3.14.4; node: v26.8.1; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 10.0 | 9.2 | 11.7 | — | 23.7 | 7.2 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 10.2 | 8.9 | 11.8 | 1.0× | 24.9 | 7.2 |
| rtk rg -n | 8 | 1,858 | 1,866 | +34% | 100% | 17.2 | 15.6 | 18.2 | 1.7× | 26.4 | 12.2 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +281% | 0% | 30.8 | 29.6 | 32.9 | 3.1× | 27.7 | 13.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +34% | 100% | 26.2 | 25.2 | 27.7 | 2.6× | 23.4 | 12.2 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +34% | 100% | 10.7 | 9.6 | 13.0 | 1.1× | 20.6 | 6.5 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | base | 100% | 10.8 | 9.8 | 11.4 | — | 8.2 | 8.6 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 10.8 | 9.9 | 11.8 | 1.0× | 8.2 | 8.6 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -12% | 22% | 9.8 | 8.7 | 11.1 | 0.9× | 7.0 | 12.2 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1441% | 0% | 9.7 | 8.5 | 10.9 | 0.9× | 6.9 | 12.3 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1613% | 100% | 8.7 | 7.6 | 9.7 | 0.8× | 6.0 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 5.7 | 5.0 | 6.9 | — | 3.3 | 4.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.4 | 7.6 | 9.7 | 1.5× | 6.0 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 8.4 | 7.6 | 9.0 | 1.5× | 5.9 | 11.0 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 15.8 | 14.9 | 17.4 | — | 19.4 | 8.4 |
| rtk git diff | 4 | 2,372 | 2,376 | +2483% | 100% files named | 24.0 | 21.2 | 27.2 | 1.5× | 20.5 | 11.8 |
| rtk git status ¹ | 4 | 90 | 94 | +2% | 100% files named | 23.6 | 21.9 | 27.3 | 1.5× | 20.5 | 11.2 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +57% | 100% files named | 10.1 | 9.1 | 11.4 | 0.6× | 7.5 | 8.2 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 158 | 166 | base | 100% | 31.0 | 29.2 | 35.3 | — | 26.5 | 14.3 |
| rtk test | 7 | 118 | 125 | -25% | 14% | 33.0 | 30.0 | 36.0 | 1.1× | 28.8 | 14.3 |
| rtk err | 7 | 4,507 | 4,514 | +2619% | 57% | 32.9 | 29.9 | 35.3 | 1.1× | 29.9 | 14.3 |
| rtk summary | 7 | 120 | 127 | -23% | 57% | 45.1 | 42.7 | 47.9 | 1.5× | 40.9 | 14.3 |
| raw output | 4 | 6,035 | 6,039 | +3538% | 100% | 24.8 | 23.3 | 27.2 | 0.8× | 21.6 | 14.3 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 44.7 | 43.8 | 47.5 | 1.0× | 434 | 9.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 43.8 | 41.8 | 44.6 | — | 444 | 9.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | -83% | 12% | 55.0 | 53.1 | 56.1 | 1.3× | 393 | 13.8 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -81% | 0% | 153 | 150 | 156 | 3.5× | 165 | 18.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -83% | 12% | 126 | 121 | 128 | 2.9× | 124 | 13.5 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 100% | 43.3 | 41.3 | 43.8 | 1.0× | 377 | 6.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | base | 100% | 12.5 | 12.0 | 13.2 | — | 10.0 | 9.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 12.7 | 11.5 | 13.7 | 1.0× | 10.2 | 9.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -92% | 0% | 9.7 | 8.9 | 11.1 | 0.8× | 7.0 | 12.8 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1512% | 0% | 10.1 | 9.2 | 10.6 | 0.8× | 7.2 | 13.1 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1680% | 100% | 8.7 | 7.9 | 9.7 | 0.7× | 6.0 | 11.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 5.9 | 5.0 | 6.5 | — | 3.3 | 4.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.3 | 7.5 | 9.7 | 1.4× | 6.0 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 8.2 | 7.6 | 9.8 | 1.4× | 6.0 | 11.0 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 26.8 | 25.1 | 28.1 | — | 64.3 | 9.8 |
| rtk git diff | 4 | 7,929 | 7,933 | +1060% | 100% files named | 37.0 | 34.5 | 39.5 | 1.4× | 71.9 | 12.1 |
| rtk git status ¹ | 4 | 702 | 706 | +3% | 100% files named | 48.6 | 46.4 | 51.6 | 1.8× | 84.6 | 11.2 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | +42% | 100% files named | 15.8 | 15.5 | 17.2 | 0.6× | 32.8 | 9.6 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 167 | 175 | base | 100% | 33.5 | 32.9 | 35.7 | — | 29.5 | 14.4 |
| rtk test | 7 | 127 | 134 | -23% | 14% | 35.3 | 33.5 | 38.5 | 1.1× | 31.7 | 14.5 |
| rtk err | 7 | 82,504 | 82,511 | +47049% | 57% | 39.7 | 37.6 | 42.4 | 1.2× | 39.8 | 14.4 |
| rtk summary | 7 | 130 | 137 | -22% | 57% | 244 | 240 | 249 | 7.3× | 239 | 14.5 |
| raw output | 4 | 108,039 | 108,043 | +61639% | 100% | 26.2 | 25.4 | 27.6 | 0.8× | 22.7 | 14.4 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 138 | 146 | base | 100% | 326 | 314 | 328 | — | 318 | 49.6 |
| rtk pytest | 3 | 191 | 194 | +33% | 100% | 308 | 301 | 314 | 0.9× | 305 | 48.9 |
| raw pytest | 4 | 418 | 422 | +189% | 100% | 315 | 302 | 319 | 1.0× | 310 | 49.5 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 151 | 157 | base | 100% | 39.5 | 39.0 | 41.1 | — | 36.8 | 20.9 |
| rtk cargo test | 4 | 216 | 220 | +40% | 100% | 40.8 | 38.8 | 45.5 | 1.0× | 41.6 | 20.9 |
| raw cargo test | 2 | 3,036 | 3,038 | +1835% | 100% | 32.5 | 31.6 | 33.4 | 0.8× | 31.1 | 20.9 |

#### TypeScript: tsc on 40 files, 3 errors

**macOS, Apple M5 Pro**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | base | 100% | 426 | 422 | 431 | — | 908 | 206.4 |
| rtk tsc | 7 | 112 | 119 | +47% | 100% | 429 | 425 | 433 | 1.0× | 912 | 207.0 |
| raw tsc | 5 | 77 | 82 | +1% | 100% | 422 | 415 | 426 | 1.0× | 898 | 207.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | base | 100% | 152 | 149 | 155 | — | 187 | 82.6 |
| rtk lint eslint | 5 | 108 | 113 | +33% | 100% | 157 | 152 | 158 | 1.0× | 190 | 80.7 |
| raw eslint | 2 | 208 | 210 | +147% | 100% | 147 | 143 | 149 | 1.0× | 182 | 80.9 |

#### Vitest: 30 test files, 3 failing

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 169 | 176 | base | 100% | 608 | 585 | 697 | — | 4,626 | 107.3 |
| rtk vitest ¹ | 5 | 69 | 74 | -58% | 0% | 607 | 557 | 675 | 1.0× | 4,478 | 106.4 |
| raw vitest | 3 | 742 | 745 | +323% | 100% | 629 | 606 | 649 | 1.0× | 4,537 | 107.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macOS, Apple M5 Pro**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 176 | 182 | base | 100% | 971 | 844 | 990 | — | 6,737 | 90.8 |
| rtk npm test | 4 | 551 | 555 | +205% | 100% | 944 | 864 | 975 | 1.0× | 6,790 | 90.7 |
| rtk test npm test | 5 | 107 | 112 | -38% | 57% | 954 | 856 | 963 | 1.0× | 6,701 | 90.8 |
| rtk jest | 3 | 1,701 | 1,704 | +836% | 100% | 833 | 773 | 885 | 0.9× | 6,601 | 91.0 |
| raw npm test | 2 | 563 | 565 | +210% | 100% | 933 | 845 | 967 | 1.0× | 6,639 | 91.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macOS, Apple M5 Pro**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 158 | 200 | base | 4/4 PNGs | 730 | 705 | 732 | — | 1,374 | 202.9 |
| agent-browser (12 calls) ¹ | 113 | 244 | 357 | +78% | 4/4 PNGs | 971 | 937 | 975 | 1.3× | 1,639 | 205.6 |
| agent-browser batch (1 call) | 119 | 244 | 363 | +82% | 4/4 PNGs | 947 | 871 | 949 | 1.3× | 1,591 | 203.8 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 466 | 447 | 477 | — | 1,192 | 200.1 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 520 | 505 | 557 | 1.1× | 1,287 | 198.9 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 681 | 679 | 686 | 1.5× | 1,548 | 202.8 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 664 | 627 | 670 | 1.4× | 1,460 | 202.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 114 | 112 | 115 | 0.2× | 12.4 | 10.6 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 485 | 411 | 490 | — | 1,205 | 203.1 |
| agent-browser (4 calls) | 32 | 158 | 190 | +13% | 100% | 692 | 657 | 704 | 1.4× | 1,651 | 205.5 |
| agent-browser batch (1 call) | 34 | 159 | 193 | +15% | 100% | 674 | 657 | 676 | 1.4× | 1,535 | 203.8 |

#### Accessibility tree of the whole page

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 517 | 454 | 521 | — | 1,325 | 203.3 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 676 | 666 | 678 | 1.3× | 1,668 | 205.3 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 647 | 620 | 655 | 1.3× | 1,537 | 204.2 |

#### Accessibility tree of one form

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 533 | 491 | 557 | — | 1,496 | 203.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 737 | 691 | 746 | 1.4× | 1,864 | 205.6 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 654 | 639 | 660 | 1.2× | 1,583 | 205.2 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macOS, Apple M5 Pro**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 8.0 | 8.6 |
| console | 7.2 | 8.5 |
| screenshot #card | 70.5 | 82.1 |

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
