# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.33; commit: 37fd5ab + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 17.1 | 16.2 | 18.2 | — | 13.4 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 16.3 | 14.5 | 226 | — | 24.6 | 1.8 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 38.0 | 34.0 | 250 | 2.3× | 82.6 | 2.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 112 | 108 | 119 | — | 89.3 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 98.6 | 90.1 | 327 | 6.0× | 150 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 15.9 | 15.0 | 16.9 | 1.0× | 22.3 | 3.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 10.2 | 9.2 | 10.7 | — | 2.2 | 1.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 9.6 | 8.5 | 11.4 | — | 11.2 | 1.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 20.4 | 18.7 | 21.2 | — | 15.6 | 2.7 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 20.1 | 18.0 | 21.5 | — | 17.9 | 2.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 20.6 | 18.9 | 21.6 | — | 11.2 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 8.2 | 7.8 | 8.4 | — | 6.7 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 18.4 | 18.0 | 19.0 | — | 11.2 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 18.9 | 17.7 | 19.1 | — | 20.1 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 32.5 | 29.4 | 35.3 | — | 29.0 | 2.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 31.4 | 29.6 | 33.5 | 1.0× | 31.2 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 29.4 | 28.5 | 30.8 | 0.9× | 17.9 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 55.0 | 53.2 | 59.2 | 1.7× | 71.4 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 40.6 | 36.1 | 42.6 | — | 42.4 | 2.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 32.0 | 30.0 | 34.7 | 0.8× | 22.3 | 2.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 55.9 | 53.5 | 59.7 | 1.4× | 58.0 | 2.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 27.8 | 25.1 | 29.4 | — | 26.8 | 3.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 28.1 | 24.7 | 236 | 1.0× | 91.5 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 25.4 | 23.9 | 27.1 | 0.9× | 15.6 | 3.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 84.4 | 75.6 | 85.2 | — | 73.7 | 3.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 36.3 | 33.4 | 41.1 | — | 37.9 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 48.9 | 47.5 | 50.2 | — | 42.4 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 50.9 | 47.6 | 52.7 | — | 44.6 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 82.3 | 56.6 | 83.6 | — | 69.2 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 24.9 | 23.9 | 25.7 | — | 24.6 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 42.2 | 39.8 | 45.3 | — | 199 | 4.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 37.5 | 35.8 | 43.3 | — | 243 | 3.7 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 74.8 | 65.9 | 75.7 | — | 312 | 3.8 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 846 | 782 | 1,035 | — | 821 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 957 | 755 | 1,036 | — | 833 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 43.5 | 36.6 | 47.6 | 1.2× | 279 | 4.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 11.5 | 10.8 | 11.6 | — | 6.7 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.4 | 10.8 | 11.6 | — | 6.7 | 2.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 21.1 | 20.3 | 24.4 | — | 13.4 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 21.2 | 20.7 | 22.1 | — | 20.1 | 3.4 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 20.5 | 20.1 | 21.2 | — | 13.4 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 9.5 | 8.3 | 10.9 | — | 6.7 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 20.8 | 18.9 | 21.3 | — | 15.6 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 20.5 | 19.0 | 20.9 | — | 15.6 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 36.6 | 35.1 | 39.3 | — | 35.7 | 12.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 39.2 | 37.0 | 245 | 1.1× | 73.7 | 12.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 34.7 | 34.0 | 35.1 | 0.9× | 75.9 | 12.4 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 61.8 | 58.7 | 63.6 | 1.7× | 80.4 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 54.3 | 50.4 | 57.3 | — | 127 | 12.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 48.8 | 43.5 | 50.1 | 0.9× | 87.1 | 12.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 74.5 | 69.6 | 77.1 | 1.4× | 107 | 12.4 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 31.7 | 25.3 | 36.1 | — | 22.3 | 5.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 28.7 | 24.9 | 31.7 | 0.9× | 20.1 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 26.6 | 24.7 | 28.4 | 0.8× | 29.0 | 5.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 96.1 | 83.2 | 278 | — | 116 | 5.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 40.0 | 37.7 | 41.3 | — | 29.0 | 5.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 53.5 | 51.0 | 265 | — | 73.7 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 58.5 | 54.9 | 61.1 | — | 64.7 | 5.8 |
| rtk summary | 7 | 131 | 138 | — | 57% | 345 | 281 | 352 | — | 324 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 28.6 | 26.0 | 29.7 | — | 24.6 | 5.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 134 | 142 | — | 100% | 783 | 704 | 893 | — | 791 | 40.3 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 756 | 737 | 923 | — | 794 | 40.5 |
| raw pytest | 4 | 448 | 452 | — | 100% | 692 | 673 | 709 | — | 691 | 40.4 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 135 | 141 | — | 100% | 293 | 82.8 | 306 | — | 175 | 3.2 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 117 | 106 | 120 | — | 116 | 4.2 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 67.5 | 61.7 | 68.8 | — | 119 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 142 | 135 | 147 | — | 266 | 177.3 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 334 | 125 | 334 | — | 188 | 177.8 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 577 | 548 | 607 | — | 1,238 | 228.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 727 | 581 | 786 | — | 1,244 | 228.5 |
| raw tsc | 5 | 80 | 85 | — | 100% | 558 | 543 | 576 | — | 1,212 | 228.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 225 | 220 | 226 | — | 228 | 85.5 |
| rtk lint eslint | 5 | 107 | 112 | — | 100% | 266 | 258 | 267 | — | 306 | 86.0 |
| raw eslint | 2 | 163 | 165 | — | 100% | 220 | 211 | 222 | — | 247 | 85.8 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | — | 100% | 674 | 656 | 872 | — | 4,712 | 142.1 |
| rtk vitest ¹ | 5 | 51 | 56 | — | 0% | 907 | 673 | 925 | — | 4,962 | 142.2 |
| raw vitest | 3 | 720 | 723 | — | 100% | 856 | 831 | 858 | — | 4,912 | 142.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 173 | 179 | — | 100% | 1,564 | 1,503 | 1,565 | — | 15,981 | 118.8 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 1,523 | 1,504 | 1,554 | — | 16,034 | 118.4 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 1,552 | 1,366 | 1,619 | — | 16,203 | 118.7 |
| rtk jest | 3 | 2,012 | 2,015 | — | 100% | 1,338 | 1,300 | 1,352 | — | 15,975 | 118.2 |
| raw npm test | 2 | 558 | 560 | — | 100% | 1,561 | 1,469 | 1,628 | — | 15,756 | 118.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | — | 4/4 PNGs | 803 | 800 | 819 | — | 1,991 | 118.9 |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | — | 4/4 PNGs | 1,265 | 1,105 | 1,289 | — | 2,675 | 130.6 |
| agent-browser batch (1 call) | 119 | 180 | 299 | — | 4/4 PNGs | 1,002 | 957 | 1,153 | — | 2,503 | 127.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 367 | 361 | 568 | — | 1,462 | 43.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 658 | 503 | 697 | — | 1,728 | 60.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 934 | 897 | 1,016 | — | 2,631 | 113.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 806 | 637 | 837 | — | 2,494 | 94.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 124 | 123 | 124 | — | 62.5 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 306 | 292 | 447 | — | 1,247 | 43.2 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 554 | 525 | 702 | — | 2,312 | 50.8 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 636 | 496 | 660 | — | 1,875 | 43.4 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 552 | 515 | 558 | — | 1,753 | 96.2 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 801 | 719 | 919 | — | 2,488 | 108.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 745 | 516 | 777 | — | 2,350 | 43.3 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 587 | 442 | 639 | — | 1,553 | 113.6 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 806 | 540 | 844 | — | 2,366 | 107.4 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 757 | 517 | 769 | — | 2,238 | 88.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 14.4 | 15.2 |
| console | 14.3 | 16.7 |
| screenshot #card | 33.9 | 37.4 |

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
