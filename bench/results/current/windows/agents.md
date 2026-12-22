# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.34; commit: 98ef765 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 222 | 20.0 | 289 | — | 26.8 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 25.2 | 17.1 | 284 | — | 8.9 | 1.7 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 299 | 44.6 | 593 | 11.9× | 141 | 3.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 380 | 142 | 629 | — | 114 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 143 | 93.8 | 669 | 5.7× | 136 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 55.4 | 18.0 | 231 | 2.2× | 8.9 | 3.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 13.8 | 12.3 | 14.7 | — | 17.9 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 13.7 | 13.1 | 14.2 | — | 11.2 | 1.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 28.9 | 25.8 | 31.1 | — | 26.8 | 2.7 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 29.5 | 26.4 | 32.5 | — | 17.9 | 2.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 26.6 | 24.5 | 27.2 | — | 20.1 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 12.0 | 9.8 | 13.6 | — | 2.2 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 30.3 | 25.5 | 312 | — | 15.6 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 33.1 | 26.0 | 47.2 | — | 11.2 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 48.5 | 45.1 | 50.9 | — | 46.9 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 50.6 | 45.1 | 293 | 1.0× | 40.2 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 37.2 | 35.8 | 43.1 | 0.8× | 33.5 | 2.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 61.6 | 58.5 | 70.5 | 1.3× | 89.3 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 305 | 51.9 | 307 | — | 214 | 2.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 38.8 | 35.8 | 43.3 | 0.1× | 35.7 | 2.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 60.8 | 56.4 | 69.2 | 0.2× | 55.8 | 2.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 37.5 | 36.6 | 46.4 | — | 40.2 | 3.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 35.5 | 33.3 | 305 | 0.9× | 42.4 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 27.9 | 24.8 | 32.0 | 0.7× | 26.8 | 3.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 74.5 | 68.2 | 80.4 | — | 69.2 | 3.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 343 | 42.7 | 422 | — | 80.4 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 60.1 | 56.7 | 66.8 | — | 49.1 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 56.5 | 55.0 | 67.0 | — | 64.7 | 5.9 |
| rtk summary | 7 | 121 | 128 | — | 57% | 91.7 | 82.0 | 106 | — | 82.6 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 28.7 | 25.9 | 45.8 | — | 26.8 | 5.9 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 50.2 | 44.3 | 113 | — | 315 | 4.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 43.6 | 40.6 | 281 | — | 241 | 3.9 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 118 | 96.3 | 153 | — | 337 | 4.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 996 | 906 | 1,208 | — | 842 | 8.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 975 | 831 | 994 | — | 812 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 48.5 | 41.4 | 128 | 1.1× | 310 | 3.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 14.8 | 12.6 | 15.9 | — | 4.5 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 13.6 | 12.8 | 14.5 | — | 4.5 | 2.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 34.0 | 32.1 | 34.4 | — | 26.8 | 3.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 34.8 | 32.7 | 35.5 | — | 17.9 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 32.1 | 31.3 | 34.5 | — | 22.3 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 11.4 | 9.4 | 16.4 | — | 8.9 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 32.1 | 30.1 | 34.4 | — | 15.6 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 31.2 | 29.8 | 45.8 | — | 11.2 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 51.9 | 49.2 | 54.3 | — | 82.6 | 12.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 54.8 | 46.5 | 56.4 | 1.1× | 58.0 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 41.4 | 35.8 | 42.4 | 0.8× | 67.0 | 12.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 77.2 | 68.6 | 78.2 | 1.5× | 87.1 | 12.6 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 67.3 | 64.3 | 68.6 | — | 118 | 12.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 50.2 | 45.4 | 51.6 | 0.7× | 82.6 | 12.6 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 81.1 | 76.0 | 92.0 | 1.2× | 107 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 39.0 | 37.1 | 40.2 | — | 44.6 | 5.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 42.0 | 37.0 | 306 | 1.1× | 75.9 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.9 | 25.7 | 31.1 | 0.7× | 31.2 | 5.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 86.7 | 81.3 | 90.3 | — | 64.7 | 5.8 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 43.3 | 41.0 | 45.6 | — | 37.9 | 5.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 73.2 | 71.7 | 86.5 | — | 58.0 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 83.3 | 75.3 | 329 | — | 60.3 | 5.8 |
| rtk summary | 7 | 131 | 138 | — | 57% | 365 | 348 | 602 | — | 406 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 30.4 | 26.2 | 284 | — | 26.8 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 134 | 142 | — | 100% | 729 | 716 | 783 | — | 728 | 45.8 |
| rtk pytest | 3 | 189 | 192 | — | 100% | 753 | 739 | 771 | — | 716 | 45.9 |
| raw pytest | 4 | 448 | 452 | — | 100% | 706 | 696 | 716 | — | 722 | 45.9 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 136 | 142 | — | 100% | 87.8 | 81.0 | 96.9 | — | 84.4 | 3.2 |
| rtk cargo test | 4 | 216 | 220 | — | 100% | 130 | 119 | 395 | — | 175 | 4.2 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 322 | 66.2 | 327 | — | 71.9 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 172 | 151 | 414 | — | 266 | 177.5 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 616 | 137 | 625 | — | 278 | 177.3 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 562 | 530 | 834 | — | 1,281 | 229.1 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 566 | 558 | 719 | — | 1,125 | 228.8 |
| raw tsc | 5 | 80 | 85 | — | 100% | 534 | 516 | 540 | — | 1,153 | 229.0 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 209 | 206 | 212 | — | 269 | 87.6 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 250 | 245 | 255 | — | 272 | 88.1 |
| raw eslint | 2 | 163 | 165 | — | 100% | 202 | 196 | 204 | — | 244 | 87.8 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | — | 100% | 932 | 914 | 956 | — | 4,788 | 142.3 |
| rtk vitest ¹ | 5 | 51 | 56 | — | 0% | 1,246 | 730 | 1,284 | — | 4,794 | 139.7 |
| raw vitest | 3 | 720 | 723 | — | 100% | 939 | 642 | 958 | — | 4,647 | 141.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 174 | 180 | — | 100% | 2,126 | 1,566 | 2,309 | — | 15,191 | 118.8 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 1,719 | 1,596 | 1,735 | — | 15,262 | 118.4 |
| rtk test npm test | 5 | 104 | 109 | — | 57% | 1,568 | 1,393 | 1,618 | — | 14,634 | 118.8 |
| rtk jest | 3 | 1,701 | 1,704 | — | 100% | 1,349 | 1,326 | 1,470 | — | 14,600 | 118.2 |
| raw npm test | 2 | 563 | 565 | — | 100% | 1,530 | 1,262 | 1,769 | — | 14,941 | 119.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | — | 4/4 PNGs | 725 | 691 | 934 | — | 2,056 | 117.3 |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | — | 4/4 PNGs | 1,285 | 974 | 1,349 | — | 2,784 | 128.3 |
| agent-browser batch (1 call) | 119 | 180 | 299 | — | 4/4 PNGs | 977 | 862 | 1,140 | — | 2,962 | 129.3 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 554 | 521 | 645 | — | 1,741 | 85.8 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 766 | 705 | 870 | — | 1,959 | 103.3 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,002 | 758 | 1,022 | — | 2,656 | 112.2 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,027 | 766 | 1,170 | — | 2,622 | 110.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 371 | 123 | 382 | — | 116 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 749 | 561 | 871 | — | 1,597 | 79.8 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 903 | 834 | 924 | — | 2,684 | 110.2 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 814 | 742 | 1,110 | — | 2,353 | 105.3 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 596 | 565 | 601 | — | 1,550 | 87.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 913 | 828 | 1,023 | — | 2,666 | 108.4 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 853 | 765 | 870 | — | 2,566 | 107.7 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 925 | 704 | 1,313 | — | 1,850 | 99.4 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,092 | 809 | 1,230 | — | 3,031 | 133.4 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,118 | 812 | 1,501 | — | 2,538 | 106.6 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 15.4 | 16.0 |
| console | 15.1 | 16.9 |
| screenshot #card | 33.7 | 37.5 |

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
