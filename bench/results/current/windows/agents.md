# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.33; commit: c1bbbcb + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 18.9 | 17.2 | 20.3 | — | 26.8 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 17.1 | 16.6 | 18.0 | — | 26.8 | 1.7 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 42.3 | 39.0 | 281 | 2.5× | 98.2 | 3.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 124 | 120 | 127 | — | 107 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 107 | 96.9 | 112 | 6.3× | 114 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 18.6 | 17.9 | 20.4 | 1.1× | 15.6 | 3.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 11.7 | 10.4 | 12.6 | — | 8.9 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 11.5 | 10.5 | 14.6 | — | 6.7 | 1.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 26.0 | 23.9 | 27.0 | — | 20.1 | 2.7 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 24.7 | 23.5 | 25.7 | — | 24.6 | 2.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 23.9 | 21.4 | 25.2 | — | 15.6 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 10.3 | 10.0 | 12.6 | — | 4.5 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 23.8 | 21.7 | 25.9 | — | 8.9 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 23.6 | 21.5 | 23.8 | — | 20.1 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 39.5 | 37.4 | 43.8 | — | 64.7 | 2.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 37.7 | 36.3 | 40.3 | 1.0× | 42.4 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 38.0 | 36.4 | 42.6 | 1.0× | 71.4 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 67.3 | 62.4 | 71.5 | 1.7× | 87.1 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 44.0 | 38.9 | 50.0 | — | 55.8 | 2.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 40.2 | 37.9 | 41.2 | 0.9× | 33.5 | 2.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 305 | 67.1 | 308 | 6.9× | 123 | 2.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 260 | 30.9 | 270 | — | 24.6 | 3.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 32.9 | 31.9 | 35.9 | 0.1× | 62.5 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 31.0 | 26.9 | 32.7 | 0.1× | 24.6 | 3.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 331 | 92.2 | 340 | — | 192 | 3.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 43.7 | 41.7 | 44.5 | — | 33.5 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 58.1 | 55.4 | 60.3 | — | 75.9 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 59.9 | 56.4 | 61.0 | — | 53.6 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 87.6 | 69.4 | 92.7 | — | 118 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 27.7 | 27.2 | 28.9 | — | 20.1 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 48.9 | 45.7 | 49.8 | — | 270 | 4.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 43.4 | 39.9 | 51.4 | — | 299 | 4.2 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 95.9 | 92.3 | 102 | — | 324 | 4.0 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 996 | 896 | 1,001 | — | 855 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 893 | 825 | 1,300 | — | 879 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 48.4 | 44.3 | 257 | 1.1× | 306 | 4.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 282 | 16.4 | 288 | — | 4.5 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 278 | 14.0 | 295 | — | 8.9 | 2.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 51.9 | 37.3 | 287 | — | 22.3 | 3.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 53.5 | 35.8 | 301 | — | 24.6 | 3.4 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 299 | 31.1 | 339 | — | 24.6 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 12.8 | 10.3 | 492 | — | 13.4 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 58.5 | 31.0 | 294 | — | 20.1 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 53.8 | 35.6 | 297 | — | 15.6 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 48.5 | 40.8 | 296 | — | 91.5 | 12.4 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 54.3 | 40.5 | 571 | 1.1× | 87.1 | 12.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 61.6 | 39.0 | 294 | 1.3× | 55.8 | 12.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 85.2 | 70.3 | 322 | 1.8× | 105 | 12.4 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 60.3 | 55.7 | 60.9 | — | 112 | 12.4 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 53.4 | 49.9 | 267 | 0.9× | 91.5 | 12.4 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 87.3 | 78.1 | 288 | 1.4× | 129 | 12.4 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 32.8 | 29.3 | 35.2 | — | 24.6 | 5.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 33.3 | 29.4 | 34.1 | 1.0× | 24.6 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.6 | 26.2 | 246 | 0.9× | 22.3 | 5.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 102 | 96.0 | 105 | — | 73.7 | 5.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 43.7 | 43.1 | 46.8 | — | 42.4 | 5.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 84.4 | 78.1 | 93.8 | — | 51.3 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 86.3 | 82.5 | 91.3 | — | 64.7 | 5.8 |
| rtk summary | 7 | 131 | 138 | — | 57% | 386 | 356 | 595 | — | 346 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 30.5 | 29.1 | 37.3 | — | 24.6 | 5.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 132 | 140 | — | 100% | 778 | 743 | 778 | — | 744 | 40.5 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 823 | 795 | 825 | — | 747 | 40.6 |
| raw pytest | 4 | 449 | 453 | — | 100% | 747 | 719 | 764 | — | 719 | 40.4 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 136 | 142 | — | 100% | 87.5 | 83.3 | 313 | — | 150 | 3.2 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 129 | 121 | 134 | — | 106 | 4.1 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 78.0 | 71.8 | 84.2 | — | 81.2 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 153 | 149 | 331 | — | 194 | 177.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 352 | 141 | 373 | — | 225 | 177.1 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 575 | 561 | 625 | — | 1,284 | 229.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 601 | 592 | 751 | — | 1,216 | 228.8 |
| raw tsc | 5 | 80 | 85 | — | 100% | 714 | 556 | 785 | — | 1,341 | 229.4 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 301 | 248 | 337 | — | 309 | 87.6 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 279 | 272 | 288 | — | 291 | 87.9 |
| raw eslint | 2 | 166 | 168 | — | 100% | 273 | 226 | 273 | — | 291 | 87.1 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | — | 100% | 869 | 856 | 872 | — | 4,853 | 142.2 |
| rtk vitest ¹ | 5 | 52 | 57 | — | 0% | 905 | 901 | 956 | — | 4,734 | 142.6 |
| raw vitest | 3 | 721 | 724 | — | 100% | 840 | 650 | 865 | — | 4,812 | 142.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 174 | 180 | — | 100% | 1,608 | 1,536 | 1,647 | — | 16,375 | 118.6 |
| rtk npm test | 4 | 551 | 555 | — | 100% | 1,530 | 1,281 | 1,590 | — | 15,784 | 118.4 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 1,621 | 1,368 | 1,690 | — | 15,953 | 118.5 |
| rtk jest | 3 | 2,014 | 2,017 | — | 100% | 1,294 | 1,071 | 1,351 | — | 15,444 | 118.3 |
| raw npm test | 2 | 558 | 560 | — | 100% | 1,359 | 1,294 | 1,483 | — | 15,500 | 118.1 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 143 | 185 | — | 4/4 PNGs | 716 | 691 | 717 | — | 1,984 | 119.1 |
| agent-browser (12 calls) ¹ | 113 | 184 | 297 | — | 4/4 PNGs | 1,063 | 960 | 1,067 | — | 2,966 | 128.7 |
| agent-browser batch (1 call) | 119 | 184 | 303 | — | 4/4 PNGs | 874 | 846 | 891 | — | 2,644 | 128.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 596 | 345 | 768 | — | 1,653 | 79.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 979 | 768 | 1,020 | — | 2,072 | 110.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,038 | 851 | 1,379 | — | 2,744 | 114.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 899 | 610 | 945 | — | 2,394 | 94.5 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 124 | 122 | 124 | — | 21.9 | 3.4 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 754 | 587 | 829 | — | 1,466 | 79.2 |
| agent-browser (4 calls) | 32 | 152 | 184 | — | 100% | 868 | 831 | 1,533 | — | 2,828 | 108.9 |
| agent-browser batch (1 call) | 34 | 161 | 195 | — | 100% | 834 | 773 | 836 | — | 2,375 | 106.6 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 602 | 541 | 607 | — | 1,597 | 78.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 858 | 787 | 864 | — | 2,612 | 111.7 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 885 | 755 | 1,002 | — | 2,381 | 107.6 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 798 | 627 | 939 | — | 1,716 | 88.4 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,156 | 925 | 1,303 | — | 3,156 | 138.8 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,013 | 808 | 1,045 | — | 2,578 | 108.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 14.5 | 15.2 |
| console | 13.9 | 16.0 |
| screenshot #card | 34.0 | 37.5 |

#### Tasks only one side has a command for

**Windows x64, local host**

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
