# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.31; commit: 80923ca + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 17.8 | 16.3 | 18.6 | — | 8.9 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 17.3 | 14.7 | 18.8 | — | 17.9 | 1.9 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 50.8 | 49.7 | 54.7 | 2.9× | 58.0 | 3.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 194 | 170 | 334 | — | 103 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 117 | 105 | 118 | 6.7× | 91.5 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 18.2 | 16.2 | 18.7 | 1.1× | 11.2 | 2.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 11.5 | 10.6 | 11.7 | — | 6.7 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.4 | 9.8 | 11.5 | — | 4.5 | 1.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 31.4 | 30.1 | 33.8 | — | 20.1 | 2.8 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 33.4 | 32.0 | 34.2 | — | 24.6 | 2.6 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 32.0 | 31.3 | 37.9 | — | 13.4 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 10.1 | 9.5 | 13.6 | — | 8.9 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 32.0 | 28.4 | 32.2 | — | 20.1 | 2.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 32.7 | 31.3 | 36.7 | — | 22.3 | 2.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 33.7 | 32.0 | 34.8 | — | 35.7 | 2.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 33.9 | 32.8 | 35.1 | 1.0× | 29.0 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 33.2 | 30.7 | 37.5 | 1.0× | 53.6 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 69.4 | 63.6 | 70.4 | 2.1× | 49.1 | 2.4 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 39.5 | 37.3 | 40.1 | — | 64.7 | 2.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 34.5 | 33.1 | 36.5 | 0.9× | 31.2 | 2.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 74.0 | 65.2 | 75.8 | 1.9× | 82.6 | 2.4 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 29.6 | 28.6 | 32.7 | — | 29.0 | 3.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 31.0 | 28.7 | 32.0 | 1.0× | 29.0 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.2 | 25.7 | 29.2 | 1.0× | 29.0 | 3.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 98.5 | 91.0 | 99.4 | — | 96.0 | 3.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 38.6 | 35.4 | 39.7 | — | 31.2 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 81.6 | 75.9 | 82.1 | — | 35.7 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 86.2 | 80.2 | 103 | — | 62.5 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 94.0 | 87.8 | 102 | — | 82.6 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 26.8 | 25.6 | 27.3 | — | 24.6 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 43.6 | 39.4 | 44.9 | — | 210 | 4.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 43.4 | 37.1 | 185 | — | 261 | 4.5 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 92.1 | 86.5 | 245 | — | 297 | 4.1 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,021 | 892 | 1,088 | — | 873 | 8.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 870 | 817 | 1,043 | — | 830 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 47.0 | 40.1 | 51.0 | 1.1× | 246 | 4.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 12.7 | 11.2 | 12.8 | — | 4.5 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.3 | 10.5 | 159 | — | 13.4 | 2.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 31.5 | 29.4 | 33.7 | — | 17.9 | 3.1 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 35.2 | 31.5 | 180 | — | 20.1 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 31.4 | 29.7 | 34.0 | — | 13.4 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 10.4 | 8.7 | 10.8 | — | 4.5 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 29.8 | 27.4 | 181 | — | 11.2 | 2.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 33.5 | 29.5 | 36.7 | — | 13.4 | 2.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 42.2 | 39.1 | 44.3 | — | 55.8 | 12.4 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 40.9 | 38.1 | 41.6 | 1.0× | 58.0 | 12.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 42.4 | 38.2 | 193 | 1.0× | 109 | 12.4 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 78.3 | 73.7 | 79.8 | 1.9× | 67.0 | 12.4 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 61.4 | 56.9 | 202 | — | 127 | 12.4 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 52.0 | 49.4 | 57.1 | 0.8× | 84.8 | 12.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 95.4 | 84.6 | 97.7 | 1.6× | 103 | 12.4 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 31.8 | 30.0 | 33.0 | — | 49.1 | 5.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 30.9 | 29.0 | 34.1 | 1.0× | 33.5 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.9 | 27.3 | 32.3 | 0.9× | 42.4 | 5.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 104 | 96.3 | 110 | — | 121 | 5.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 44.0 | 39.1 | 45.4 | — | 37.9 | 5.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 83.2 | 79.7 | 105 | — | 42.4 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 85.9 | 79.9 | 120 | — | 75.9 | 5.8 |
| rtk summary | 7 | 131 | 138 | — | 57% | 388 | 357 | 421 | — | 393 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 28.4 | 26.4 | 30.8 | — | 26.8 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 133 | 141 | — | 100% | 770 | 741 | 779 | — | 744 | 40.3 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 833 | 791 | 843 | — | 778 | 40.4 |
| raw pytest | 4 | 448 | 452 | — | 100% | 738 | 730 | 743 | — | 697 | 40.3 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 137 | 143 | — | 100% | 88.2 | 86.5 | 89.3 | — | 100 | 3.2 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 131 | 120 | 132 | — | 169 | 4.0 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 71.9 | 71.3 | 72.4 | — | 90.6 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 658 | 652 | 716 | — | 1,400 | 228.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 703 | 639 | 710 | — | 1,531 | 228.5 |
| raw tsc | 5 | 80 | 85 | — | 100% | 676 | 600 | 680 | — | 1,416 | 228.6 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 287 | 273 | 293 | — | 338 | 83.9 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 328 | 327 | 339 | — | 331 | 84.1 |
| raw eslint | 2 | 163 | 165 | — | 100% | 281 | 274 | 286 | — | 359 | 84.8 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | — | — | — | — | skipped: vitest not installed (PATH or BENCH_VITEST) | — | — | — | — | — | — |
| rtk vitest | — | — | — | — | skipped: vitest not installed (PATH or BENCH_VITEST) | — | — | — | — | — | — |
| raw vitest | — | — | — | — | skipped: vitest not installed (PATH or BENCH_VITEST) | — | — | — | — | — | — |

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

jest is not installed: npm replays a recorded log of jest 30.5.2 on this same suite, so its times are not jest's.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 180 | 186 | — | 100% | 316 | 314 | 318 | — | 347 | 61.2 |
| rtk npm test | 4 | 547 | 551 | — | 100% | 341 | 314 | 344 | — | 350 | 61.4 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 358 | 349 | 497 | — | 384 | 61.2 |
| rtk jest | — | — | — | — | skipped: jest not installed | — | — | — | — | — | — |
| raw npm test | 2 | 559 | 561 | — | 100% | 300 | 281 | 312 | — | 347 | 61.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | — | 4/4 PNGs | 860 | 803 | 917 | — | 2,262 | 117.5 |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | — | 4/4 PNGs | 1,325 | 1,235 | 1,391 | — | 2,928 | 129.2 |
| agent-browser batch (1 call) | 119 | 180 | 299 | — | 4/4 PNGs | 1,123 | 1,023 | 1,126 | — | 2,706 | 125.8 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 605 | 513 | 620 | — | 1,675 | 80.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 907 | 720 | 965 | — | 1,731 | 99.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 917 | 882 | 987 | — | 2,744 | 112.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 828 | 772 | 859 | — | 2,494 | 108.7 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 122 | 121 | 122 | — | 56.2 | 3.4 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 565 | 483 | 608 | — | 1,566 | 74.0 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 898 | 806 | 1,045 | — | 2,612 | 108.0 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 829 | 688 | 852 | — | 2,288 | 99.0 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 566 | 538 | 703 | — | 1,638 | 102.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 882 | 819 | 900 | — | 2,494 | 108.4 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 819 | 759 | 848 | — | 2,497 | 108.2 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 609 | 526 | 614 | — | 1,738 | 102.7 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 880 | 825 | 953 | — | 2,669 | 107.7 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 765 | 760 | 783 | — | 2,350 | 105.2 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 14.2 | 14.8 |
| console | 13.7 | 15.6 |
| screenshot #card | 34.1 | 37.6 |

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
