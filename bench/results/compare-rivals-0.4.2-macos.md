# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 27.0.1; machine: arm64; logical CPUs: 18; bykit: bykit 0.4.2; commit: unknown; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.54.0; python: 3.14.4; node: v26.8.1; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 10.1 | 9.2 | 12.1 | — | 22.9 | 7.2 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 10.6 | 9.2 | 11.5 | 1.0× | 23.6 | 7.2 |
| rtk rg -n | 8 | 1,858 | 1,866 | +34% | 100% | 17.6 | 15.5 | 18.5 | 1.7× | 24.9 | 12.2 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +281% | 0% | 30.0 | 29.3 | 32.2 | 3.0× | 27.2 | 13.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +34% | 100% | 25.9 | 24.2 | 27.8 | 2.6× | 23.1 | 12.2 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +34% | 100% | 10.8 | 9.5 | 12.6 | 1.1× | 18.8 | 6.4 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | base | 100% | 10.7 | 9.9 | 11.7 | — | 8.1 | 8.7 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 10.2 | 9.8 | 11.4 | 1.0× | 8.0 | 8.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -12% | 22% | 9.0 | 8.5 | 10.1 | 0.8× | 6.5 | 12.2 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1441% | 0% | 9.3 | 8.3 | 9.8 | 0.9× | 6.5 | 12.3 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1613% | 100% | 8.5 | 7.6 | 9.9 | 0.8× | 5.9 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 5.4 | 4.9 | 6.4 | — | 3.1 | 4.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.1 | 7.4 | 9.1 | 1.5× | 5.8 | 11.1 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 7.8 | 7.3 | 9.1 | 1.5× | 5.6 | 11.0 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 15.0 | 13.3 | 16.2 | — | 18.1 | 8.4 |
| rtk git diff | 4 | 2,372 | 2,376 | +2483% | 100% files named | 22.6 | 21.2 | 24.8 | 1.5× | 19.7 | 11.8 |
| rtk git status ¹ | 4 | 90 | 94 | +2% | 100% files named | 23.5 | 21.6 | 25.4 | 1.6× | 19.9 | 11.2 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +57% | 100% files named | 9.6 | 8.9 | 11.1 | 0.6× | 7.2 | 8.2 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 157 | 165 | base | 100% | 29.0 | 28.4 | 33.6 | — | 25.7 | 14.3 |
| rtk test | 7 | 118 | 125 | -24% | 14% | 32.9 | 29.7 | 35.6 | 1.1× | 28.4 | 14.3 |
| rtk err | 7 | 4,507 | 4,514 | +2636% | 57% | 31.8 | 29.7 | 34.0 | 1.1× | 29.2 | 14.3 |
| rtk summary | 7 | 120 | 127 | -23% | 57% | 43.7 | 42.1 | 46.0 | 1.5× | 39.9 | 14.3 |
| raw output | 4 | 6,035 | 6,039 | +3560% | 100% | 24.1 | 22.5 | 26.4 | 0.8× | 20.8 | 14.3 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 43.8 | 43.3 | 45.8 | 1.0× | 426 | 9.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 42.6 | 41.4 | 43.6 | — | 424 | 9.2 |
| rtk rg -n | 8 | 4,720 | 4,728 | -83% | 12% | 54.1 | 52.5 | 55.5 | 1.3× | 390 | 13.7 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -81% | 0% | 153 | 150 | 159 | 3.6× | 165 | 18.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -83% | 12% | 126 | 123 | 132 | 3.0× | 125 | 13.6 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 100% | 42.4 | 41.6 | 43.3 | 1.0× | 374 | 6.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | base | 100% | 12.5 | 11.8 | 13.4 | — | 10.0 | 9.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 12.4 | 12.0 | 13.0 | 1.0× | 10.0 | 9.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -92% | 0% | 9.5 | 8.9 | 10.5 | 0.8× | 6.8 | 12.8 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1512% | 0% | 10.4 | 9.0 | 11.1 | 0.8× | 7.2 | 13.0 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1680% | 100% | 9.0 | 7.9 | 10.0 | 0.7× | 6.1 | 11.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 5.6 | 5.1 | 6.4 | — | 3.2 | 4.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 7.9 | 7.7 | 9.0 | 1.4× | 5.7 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 8.0 | 7.7 | 9.5 | 1.4× | 5.8 | 11.0 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 26.2 | 25.2 | 28.3 | — | 63.9 | 9.8 |
| rtk git diff | 4 | 7,929 | 7,933 | +1060% | 100% files named | 34.9 | 33.5 | 38.1 | 1.3× | 71.9 | 12.1 |
| rtk git status ¹ | 4 | 702 | 706 | +3% | 100% files named | 49.0 | 46.5 | 51.5 | 1.9× | 85.3 | 11.2 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | +42% | 100% files named | 15.7 | 14.9 | 17.3 | 0.6× | 33.0 | 9.6 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 168 | 176 | base | 100% | 35.0 | 31.7 | 36.5 | — | 29.8 | 14.4 |
| rtk test | 7 | 127 | 134 | -24% | 14% | 36.4 | 34.4 | 38.4 | 1.0× | 32.3 | 14.4 |
| rtk err | 7 | 82,504 | 82,511 | +46781% | 57% | 39.5 | 38.2 | 41.6 | 1.1× | 40.1 | 14.4 |
| rtk summary | 7 | 130 | 137 | -22% | 57% | 245 | 242 | 249 | 7.0× | 241 | 14.4 |
| raw output | 4 | 108,039 | 108,043 | +61288% | 100% | 26.9 | 24.7 | 28.4 | 0.8× | 23.0 | 14.4 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 136 | 144 | base | 100% | 325 | 311 | 332 | — | 321 | 49.4 |
| rtk pytest | 3 | 191 | 194 | +35% | 100% | 315 | 302 | 320 | 1.0× | 308 | 48.8 |
| raw pytest | 4 | 418 | 422 | +193% | 100% | 316 | 307 | 322 | 1.0× | 312 | 49.4 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 150 | 156 | base | 100% | 41.6 | 39.0 | 42.8 | — | 37.9 | 20.9 |
| rtk cargo test | 4 | 218 | 222 | +42% | 100% | 41.3 | 39.2 | 41.8 | 1.0× | 41.7 | 20.9 |
| raw cargo test | 2 | 3,036 | 3,038 | +1847% | 100% | 31.5 | 31.3 | 35.5 | 0.8× | 31.4 | 20.9 |

#### TypeScript: tsc on 40 files, 3 errors

**macOS, Apple M5 Pro**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 83 | 92 | base | 100% | 424 | 420 | 424 | — | 906 | 206.5 |
| rtk tsc | 7 | 112 | 119 | +29% | 100% | 426 | 421 | 430 | 1.0× | 904 | 206.6 |
| raw tsc | 5 | 77 | 82 | -11% | 100% | 421 | 418 | 425 | 1.0× | 901 | 205.6 |

#### ESLint on 40 files, 2 errors and 1 warning

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | base | 100% | 155 | 152 | 157 | — | 190 | 80.5 |
| rtk lint eslint | 5 | 110 | 115 | +35% | 100% | 154 | 152 | 155 | 1.0× | 188 | 80.9 |
| raw eslint | 2 | 208 | 210 | +147% | 100% | 148 | 146 | 150 | 1.0× | 182 | 81.4 |

#### Vitest: 30 test files, 3 failing

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 169 | 176 | base | 100% | 544 | 496 | 573 | — | 4,289 | 106.7 |
| rtk vitest ¹ | 5 | 69 | 74 | -58% | 0% | 540 | 485 | 544 | 1.0× | 4,248 | 106.6 |
| raw vitest | 3 | 742 | 745 | +323% | 100% | 514 | 497 | 556 | 0.9× | 4,303 | 107.3 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macOS, Apple M5 Pro**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 176 | 182 | base | 100% | 808 | 711 | 864 | — | 6,492 | 90.2 |
| rtk npm test | 4 | 551 | 555 | +205% | 100% | 794 | 727 | 817 | 1.0× | 6,340 | 91.1 |
| rtk test npm test | 5 | 106 | 111 | -39% | 57% | 818 | 731 | 822 | 1.0× | 6,426 | 91.2 |
| rtk jest | 3 | 1,703 | 1,706 | +837% | 100% | 697 | 632 | 767 | 0.9× | 6,457 | 91.1 |
| raw npm test | 2 | 563 | 565 | +210% | 100% | 812 | 788 | 890 | 1.0× | 6,491 | 91.3 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macOS, Apple M5 Pro**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 158 | 200 | base | 4/4 PNGs | 626 | 598 | 707 | — | 1,368 | 203.0 |
| agent-browser (12 calls) ¹ | 113 | 244 | 357 | +78% | 4/4 PNGs | 837 | 778 | 839 | 1.3× | 1,601 | 203.8 |
| agent-browser batch (1 call) | 119 | 244 | 363 | +82% | 4/4 PNGs | 769 | 698 | 777 | 1.2× | 1,544 | 205.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 444 | 436 | 451 | — | 1,185 | 200.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 537 | 504 | 540 | 1.2× | 1,273 | 199.2 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 632 | 620 | 664 | 1.4× | 1,531 | 203.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 622 | 618 | 630 | 1.4× | 1,421 | 204.2 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 118 | 115 | 120 | 0.3× | 11.3 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 407 | 396 | 410 | — | 1,036 | 202.5 |
| agent-browser (4 calls) | 32 | 162 | 194 | +15% | 100% | 625 | 588 | 627 | 1.5× | 1,471 | 205.5 |
| agent-browser batch (1 call) | 34 | 156 | 190 | +13% | 100% | 617 | 607 | 617 | 1.5× | 1,370 | 204.2 |

#### Accessibility tree of the whole page

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 417 | 403 | 455 | — | 1,117 | 203.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 601 | 586 | 605 | 1.4× | 1,503 | 205.7 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 608 | 566 | 626 | 1.5× | 1,354 | 203.7 |

#### Accessibility tree of one form

**macOS, Apple M5 Pro**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 423 | 404 | 427 | — | 1,100 | 203.6 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 664 | 638 | 674 | 1.6× | 1,558 | 205.8 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 625 | 569 | 635 | 1.5× | 1,404 | 205.9 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macOS, Apple M5 Pro**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 8.4 | 8.8 |
| console | 7.4 | 8.8 |
| screenshot #card | 52.4 | 59.3 |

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
