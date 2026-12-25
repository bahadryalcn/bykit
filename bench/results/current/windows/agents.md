# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.36; commit: 869656d + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.113
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 22.7 | 19.5 | 23.3 | — | 15.6 | 1.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 21.5 | 19.2 | 22.8 | — | 26.8 | 1.8 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 57.0 | 47.8 | 60.4 | 2.7× | 58.0 | 3.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 159 | 133 | 191 | — | 134 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 128 | 105 | 152 | 6.0× | 127 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 20.8 | 17.1 | 22.7 | 1.0× | 37.9 | 2.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 17.6 | 14.9 | 25.0 | — | 8.9 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 16.2 | 14.1 | 21.5 | — | 4.5 | 1.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 30.2 | 27.1 | 32.1 | — | 17.9 | 2.8 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 33.0 | 26.5 | 34.2 | — | 17.9 | 2.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 27.1 | 24.5 | 28.8 | — | 24.6 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 29.1 | 12.2 | 32.4 | — | 4.5 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 36.9 | 26.4 | 38.7 | — | 22.3 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 26.9 | 24.6 | 43.1 | — | 13.4 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 53.8 | 48.7 | 56.1 | — | 49.1 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 55.0 | 49.5 | 57.2 | 1.0× | 37.9 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 41.2 | 37.9 | 45.7 | 0.8× | 35.7 | 2.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 68.2 | 62.8 | 71.7 | 1.3× | 55.8 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 65.1 | 54.4 | 74.8 | — | 84.8 | 2.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 37.8 | 34.5 | 44.0 | 0.6× | 31.2 | 2.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 78.5 | 69.8 | 84.1 | 1.2× | 141 | 2.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 45.5 | 40.5 | 70.9 | — | 91.5 | 3.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 49.6 | 39.8 | 60.3 | 1.1× | 26.8 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 33.5 | 30.3 | 42.4 | 0.7× | 24.6 | 3.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 105 | 92.3 | 107 | — | 82.6 | 3.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 43.8 | 42.3 | 48.0 | — | 42.4 | 5.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 81.8 | 74.2 | 85.6 | — | 51.3 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 80.1 | 74.3 | 84.4 | — | 49.1 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 96.6 | 75.1 | 106 | — | 71.4 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 28.0 | 25.6 | 31.0 | — | 22.3 | 5.9 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 53.9 | 45.1 | 54.9 | — | 355 | 4.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 48.6 | 44.3 | 55.7 | — | 286 | 4.0 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 102 | 98.1 | 112 | — | 353 | 4.7 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,027 | 978 | 1,146 | — | 996 | 8.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 992 | 908 | 1,164 | — | 929 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 50.7 | 47.3 | 60.4 | 1.0× | 388 | 4.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 15.8 | 14.3 | 16.6 | — | 8.9 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 15.7 | 14.4 | 17.0 | — | 11.2 | 2.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 37.7 | 33.4 | 46.2 | — | 17.9 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 40.8 | 35.4 | 42.2 | — | 29.0 | 3.4 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 37.9 | 35.3 | 41.2 | — | 11.2 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 14.5 | 12.3 | 15.8 | — | 13.4 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 34.8 | 33.5 | 40.8 | — | 22.3 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 35.0 | 33.3 | 38.8 | — | 26.8 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 64.3 | 54.2 | 69.5 | — | 109 | 12.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 58.9 | 53.8 | 61.3 | 0.9× | 105 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 49.1 | 38.9 | 53.4 | 0.8× | 82.6 | 12.6 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 86.1 | 75.6 | 91.7 | 1.3× | 75.9 | 12.6 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 89.5 | 73.1 | 155 | — | 176 | 12.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 67.5 | 56.0 | 76.1 | 0.8× | 98.2 | 12.6 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 106 | 93.0 | 126 | 1.2× | 100 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 53.3 | 49.4 | 74.8 | — | 51.3 | 5.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 60.1 | 45.0 | 72.1 | 1.1× | 53.6 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 38.9 | 33.2 | 43.6 | 0.7× | 44.6 | 5.8 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 121 | 113 | 140 | — | 91.5 | 5.8 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 59.9 | 52.4 | 75.7 | — | 55.8 | 5.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 90.3 | 88.4 | 105 | — | 73.7 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 97.8 | 88.7 | 102 | — | 69.2 | 5.9 |
| rtk summary | 7 | 131 | 138 | — | 57% | 464 | 427 | 473 | — | 438 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 37.2 | 34.4 | 45.3 | — | 31.2 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 133 | 141 | — | 100% | 745 | 736 | 754 | — | 759 | 45.7 |
| rtk pytest | 3 | 189 | 192 | — | 100% | 803 | 760 | 831 | — | 738 | 45.5 |
| raw pytest | 4 | 447 | 451 | — | 100% | 809 | 704 | 820 | — | 750 | 45.9 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 135 | 141 | — | 100% | 88.4 | 81.5 | 93.1 | — | 93.8 | 3.2 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 126 | 118 | 128 | — | 138 | 4.2 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 75.0 | 68.3 | 76.7 | — | 81.2 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 147 | 142 | 147 | — | 209 | 177.3 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 132 | 129 | 133 | — | 181 | 177.5 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 617 | 540 | 623 | — | 1,275 | 228.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 659 | 587 | 675 | — | 1,303 | 229.3 |
| raw tsc | 5 | 80 | 85 | — | 100% | 588 | 543 | 610 | — | 1,275 | 228.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 255 | 252 | 271 | — | 284 | 87.9 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 305 | 293 | 311 | — | 319 | 87.7 |
| raw eslint | 2 | 160 | 162 | — | 100% | 247 | 239 | 252 | — | 303 | 88.4 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | — | 100% | 788 | 669 | 791 | — | 4,872 | 141.5 |
| rtk vitest ¹ | 5 | 50 | 55 | — | 0% | 869 | 787 | 1,050 | — | 4,934 | 140.9 |
| raw vitest | 3 | 723 | 726 | — | 100% | 727 | 678 | 1,055 | — | 4,928 | 140.0 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 176 | 182 | — | 100% | 1,446 | 1,361 | 1,650 | — | 15,931 | 118.8 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 1,673 | 1,382 | 1,744 | — | 15,816 | 118.0 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 1,453 | 1,417 | 1,983 | — | 16,178 | 118.7 |
| rtk jest | 3 | 1,697 | 1,700 | — | 100% | 1,270 | 1,105 | 1,609 | — | 15,288 | 118.3 |
| raw npm test | 2 | 558 | 560 | — | 100% | 1,381 | 1,325 | 1,514 | — | 15,725 | 117.9 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 141 | 183 | — | 4/4 PNGs | 835 | 827 | 862 | — | 2,100 | 116.6 |
| agent-browser (12 calls) ¹ | 113 | 176 | 289 | — | 4/4 PNGs | 1,147 | 1,111 | 1,199 | — | 2,894 | 129.4 |
| agent-browser batch (1 call) | 119 | 176 | 295 | — | 4/4 PNGs | 1,073 | 1,022 | 1,109 | — | 2,609 | 129.8 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 644 | 622 | 663 | — | 1,725 | 78.7 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 946 | 840 | 1,032 | — | 2,341 | 112.2 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,212 | 867 | 1,285 | — | 2,591 | 110.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 963 | 803 | 1,051 | — | 2,678 | 116.2 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 126 | 125 | 133 | — | 31.2 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 705 | 655 | 828 | — | 1,944 | 90.8 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 1,050 | 873 | 1,052 | — | 2,912 | 113.2 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 956 | 820 | 975 | — | 2,597 | 107.5 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 969 | 764 | 1,019 | — | 1,859 | 80.3 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,158 | 1,054 | 1,289 | — | 3,250 | 113.7 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,121 | 1,003 | 1,664 | — | 3,191 | 110.3 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,049 | 684 | 1,135 | — | 2,316 | 90.6 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,272 | 1,106 | 1,372 | — | 3,319 | 108.0 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,047 | 953 | 1,168 | — | 3,209 | 108.4 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 23.5 | 24.2 |
| console | 23.3 | 27.0 |
| screenshot #card | 39.7 | 50.4 |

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
