# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.35; commit: 174af13 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 19.0 | 18.5 | 19.3 | — | 13.4 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 18.6 | 17.6 | 19.0 | — | 8.9 | 1.7 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 54.0 | 51.3 | 79.5 | 2.9× | 31.2 | 3.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 201 | 175 | 257 | — | 107 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 107 | 105 | 175 | 5.8× | 138 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 19.6 | 17.7 | 21.2 | 1.1× | 31.2 | 2.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 13.4 | 12.3 | 14.5 | — | 4.5 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 12.6 | 12.0 | 14.2 | — | 4.5 | 1.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 51.2 | 41.3 | 58.5 | — | 13.4 | 2.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 51.1 | 37.3 | 60.3 | — | 22.3 | 2.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 54.8 | 36.6 | 60.4 | — | 11.2 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 11.7 | 10.7 | 12.1 | — | 13.4 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 32.5 | 30.2 | 35.7 | — | 20.1 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 32.7 | 31.6 | 65.8 | — | 20.1 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 45.6 | 41.6 | 50.1 | — | 44.6 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 44.4 | 41.6 | 44.6 | 1.0× | 35.7 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 34.4 | 30.9 | 35.9 | 0.8× | 26.8 | 2.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 65.4 | 61.7 | 68.0 | 1.4× | 62.5 | 2.6 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 52.7 | 48.1 | 55.3 | — | 75.9 | 2.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 35.2 | 31.3 | 36.8 | 0.7× | 24.6 | 2.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 67.7 | 65.7 | 69.9 | 1.3× | 62.5 | 2.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 39.6 | 38.6 | 40.8 | — | 37.9 | 3.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 41.3 | 38.3 | 42.8 | 1.0× | 35.7 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.6 | 28.2 | 29.2 | 0.7× | 22.3 | 3.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 90.0 | 86.1 | 91.0 | — | 69.2 | 3.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 140 | 148 | — | 100% | 44.8 | 39.8 | 49.3 | — | 40.2 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 79.4 | 74.9 | 80.4 | — | 40.2 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 84.9 | 79.1 | 86.8 | — | 55.8 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 99.4 | 96.0 | 107 | — | 125 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 28.7 | 27.1 | 29.0 | — | 26.8 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 67.7 | 53.9 | 73.2 | — | 366 | 4.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 54.4 | 46.4 | 62.2 | — | 348 | 3.7 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 121 | 108 | 127 | — | 415 | 4.4 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,133 | 1,026 | 1,291 | — | 1,013 | 8.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,065 | 914 | 1,252 | — | 973 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 137 | 53.0 | 334 | 2.5× | 346 | 4.4 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 15.3 | 14.3 | 16.4 | — | 2.2 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 14.1 | 12.1 | 14.8 | — | 4.5 | 2.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 33.5 | 30.9 | 41.7 | — | 20.1 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 32.2 | 29.9 | 34.4 | — | 13.4 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 32.5 | 31.6 | 35.5 | — | 11.2 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 44.1 | 12.8 | 57.6 | — | 11.2 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 66.7 | 34.8 | 70.3 | — | 37.9 | 2.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 60.5 | 35.4 | 72.6 | — | 29.0 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 121 | 57.4 | 155 | — | 109 | 12.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 106 | 60.0 | 121 | 0.9× | 75.9 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 88.8 | 72.0 | 155 | 0.7× | 98.2 | 12.6 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 156 | 86.1 | 163 | 1.3× | 123 | 12.6 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 150 | 109 | 199 | — | 190 | 12.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 84.0 | 70.5 | 104 | 0.6× | 112 | 12.6 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 132 | 104 | 145 | 0.9× | 165 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 45.8 | 42.7 | 101 | — | 42.4 | 5.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 55.4 | 41.8 | 79.6 | 1.2× | 46.9 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 36.1 | 29.5 | 42.6 | 0.8× | 37.9 | 5.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 107 | 90.2 | 171 | — | 109 | 5.9 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 51.0 | 43.0 | 58.4 | — | 37.9 | 5.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 87.7 | 78.5 | 104 | — | 62.5 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 93.2 | 85.3 | 98.3 | — | 73.7 | 5.9 |
| rtk summary | 7 | 131 | 138 | — | 57% | 428 | 373 | 462 | — | 382 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 34.4 | 30.0 | 36.7 | — | 17.9 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 133 | 141 | — | 100% | 1,301 | 988 | 1,330 | — | 1,062 | 45.5 |
| rtk pytest | 3 | 193 | 196 | — | 100% | 1,180 | 932 | 1,373 | — | 1,000 | 45.6 |
| raw pytest | 4 | 451 | 455 | — | 100% | 894 | 833 | 1,128 | — | 953 | 46.0 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 135 | 141 | — | 100% | 103 | 101 | 109 | — | 119 | 3.2 |
| rtk cargo test | 4 | 216 | 220 | — | 100% | 144 | 133 | 148 | — | 122 | 4.2 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 83.2 | 76.6 | 87.3 | — | 100 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 193 | 174 | 207 | — | 288 | 177.2 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 179 | 171 | 215 | — | 256 | 177.5 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 931 | 621 | 1,093 | — | 1,641 | 228.9 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 787 | 665 | 830 | — | 1,559 | 229.1 |
| raw tsc | 5 | 80 | 85 | — | 100% | 690 | 600 | 714 | — | 1,516 | 228.9 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 287 | 281 | 314 | — | 362 | 87.8 |
| rtk lint eslint | 5 | 107 | 112 | — | 100% | 378 | 335 | 384 | — | 375 | 88.0 |
| raw eslint | 2 | 172 | 174 | — | 100% | 289 | 255 | 333 | — | 334 | 87.8 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | — | 100% | 1,194 | 750 | 1,276 | — | 5,747 | 140.2 |
| rtk vitest ¹ | 5 | 54 | 59 | — | 0% | 1,298 | 1,247 | 1,314 | — | 5,719 | 142.2 |
| raw vitest | 3 | 723 | 726 | — | 100% | 830 | 787 | 904 | — | 5,234 | 140.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 173 | 179 | — | 100% | 2,238 | 2,037 | 2,263 | — | 16,056 | 118.6 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 2,486 | 1,817 | 3,773 | — | 16,072 | 118.8 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 2,054 | 1,969 | 2,632 | — | 16,203 | 118.9 |
| rtk jest | 3 | 1,711 | 1,714 | — | 100% | 1,639 | 1,453 | 1,900 | — | 15,462 | 118.1 |
| raw npm test | 2 | 558 | 560 | — | 100% | 1,941 | 1,814 | 1,950 | — | 16,075 | 118.5 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 145 | 187 | — | 4/4 PNGs | 969 | 858 | 1,204 | — | 2,406 | 119.9 |
| agent-browser (12 calls) ¹ | 113 | 192 | 305 | — | 4/4 PNGs | 1,523 | 1,135 | 1,576 | — | 3,497 | 128.6 |
| agent-browser batch (1 call) | 119 | 192 | 311 | — | 4/4 PNGs | 1,335 | 1,086 | 1,464 | — | 3,216 | 130.1 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 636 | 612 | 639 | — | 1,822 | 80.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,001 | 842 | 1,122 | — | 2,531 | 101.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,233 | 1,190 | 1,341 | — | 2,944 | 111.9 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,019 | 898 | 1,068 | — | 2,934 | 109.3 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 128 | 127 | 129 | — | 50.0 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 709 | 661 | 771 | — | 2,153 | 98.1 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 1,283 | 1,065 | 1,295 | — | 3,106 | 131.3 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 1,041 | 820 | 1,072 | — | 2,550 | 98.3 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 643 | 585 | 680 | — | 1,734 | 78.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 896 | 849 | 1,007 | — | 2,844 | 110.0 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 855 | 815 | 858 | — | 2,769 | 100.2 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 864 | 723 | 1,000 | — | 2,225 | 103.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,326 | 1,199 | 1,352 | — | 3,509 | 133.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,143 | 995 | 1,486 | — | 3,100 | 108.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 22.4 | 22.9 |
| console | 19.6 | 21.6 |
| screenshot #card | 37.8 | 42.4 |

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
