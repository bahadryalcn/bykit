# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.23; commit: 24d7070 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 20.4 | 19.8 | 21.2 | — | 26.8 | 2.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 19.0 | 18.7 | 19.6 | — | 33.5 | 3.4 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 53.6 | 51.9 | 56.9 | 2.8× | 73.7 | 3.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 201 | 196 | 204 | — | 125 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 135 | 129 | 135 | 7.1× | 118 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 19.9 | 18.2 | 21.1 | 1.0× | 11.2 | 3.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 20.8 | 19.1 | 21.5 | — | 15.6 | 4.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 19.0 | 18.0 | 21.2 | — | 20.1 | 4.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 37.9 | 34.8 | 43.0 | — | 20.1 | 2.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 36.7 | 34.3 | 37.3 | — | 26.8 | 2.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 36.1 | 34.1 | 36.6 | — | 20.1 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 12.1 | 10.8 | 12.1 | — | 2.2 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 35.0 | 34.7 | 39.0 | — | 20.1 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 35.0 | 33.5 | 35.7 | — | 29.0 | 2.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 53.3 | 50.3 | 55.0 | — | 51.3 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 39.4 | 37.4 | 40.5 | 0.7× | 33.5 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 82.0 | 75.7 | 84.9 | 1.5× | 64.7 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 60.1 | 58.4 | 61.7 | — | 84.8 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 43.5 | 41.3 | 45.1 | 0.7× | 42.4 | 2.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 84.7 | 79.8 | 90.9 | 1.4× | 62.5 | 2.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 50.7 | 48.0 | 52.9 | — | 96.0 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 34.4 | 32.5 | 38.7 | 0.7× | 40.2 | 3.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 115 | 108 | 117 | — | 87.1 | 3.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 48.7 | 47.0 | 49.6 | — | 51.3 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 94.1 | 89.9 | 95.5 | — | 62.5 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 92.0 | 88.9 | 94.2 | — | 60.3 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 106 | 101 | 110 | — | 103 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 34.4 | 34.0 | 36.7 | — | 31.2 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 58.5 | 53.0 | 58.9 | — | 449 | 5.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 53.3 | 50.5 | 54.6 | — | 388 | 6.3 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 108 | 104 | 111 | — | 431 | 4.1 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,213 | 1,164 | 1,247 | — | 1,087 | 8.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,124 | 1,068 | 1,135 | — | 1,045 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 52.4 | 50.1 | 58.0 | 1.0× | 348 | 3.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 22.2 | 20.5 | 24.9 | — | 17.9 | 5.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 22.5 | 20.8 | 23.8 | — | 15.6 | 5.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 35.9 | 35.0 | 36.4 | — | 29.0 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 36.1 | 34.4 | 36.3 | — | 24.6 | 3.6 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 34.3 | 33.5 | 37.8 | — | 20.1 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 11.5 | 11.2 | 12.1 | — | 13.4 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 34.0 | 33.1 | 34.5 | — | 17.9 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 33.9 | 32.6 | 35.2 | — | 15.6 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 62.7 | 59.9 | 64.9 | — | 75.9 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 51.1 | 47.8 | 52.3 | 0.8× | 84.8 | 12.4 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 92.6 | 87.8 | 96.5 | 1.5× | 84.8 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 89.0 | 87.1 | 147 | — | 205 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 66.4 | 63.5 | 67.1 | 0.7× | 105 | 12.4 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 110 | 103 | 111 | 1.2× | 158 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 50.5 | 45.7 | 51.9 | — | 75.9 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 37.3 | 34.0 | 38.9 | 0.7× | 40.2 | 5.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 129 | 115 | 179 | — | 127 | 5.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 55.4 | 49.6 | 57.7 | — | 49.1 | 5.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 90.4 | 87.5 | 92.5 | — | 60.3 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 96.5 | 93.9 | 100 | — | 91.5 | 5.8 |
| rtk summary | 7 | 131 | 138 | — | 57% | 416 | 404 | 419 | — | 386 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 37.2 | 34.0 | 39.5 | — | 29.0 | 5.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 133 | 141 | — | 100% | 1,160 | 1,120 | 1,231 | — | 1,112 | 40.4 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 1,167 | 1,118 | 1,185 | — | 1,103 | 40.5 |
| raw pytest | 4 | 447 | 451 | — | 100% | 1,135 | 1,115 | 1,164 | — | 1,100 | 40.2 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 135 | 141 | — | 100% | 106 | 104 | 108 | — | 134 | 3.2 |
| rtk cargo test | 4 | 217 | 221 | — | 100% | 153 | 149 | 156 | — | 156 | 4.2 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 88.3 | 86.4 | 90.3 | — | 96.9 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 717 | 709 | 727 | — | 1,497 | 229.2 |
| rtk tsc | 7 | 134 | 141 | — | 100% | 758 | 746 | 758 | — | 1,541 | 229.4 |
| raw tsc | 5 | 80 | 85 | — | 100% | 679 | 663 | 687 | — | 1,444 | 228.9 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 515 | 460 | 538 | — | 522 | 84.5 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 510 | 473 | 523 | — | 562 | 84.4 |
| raw eslint | 2 | 160 | 162 | — | 100% | 438 | 434 | 456 | — | 506 | 84.3 |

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
| bykit run -- npm test | 6 | 176 | 182 | — | 100% | 448 | 398 | 466 | — | 422 | 61.1 |
| rtk npm test | 4 | 547 | 551 | — | 100% | 486 | 413 | 495 | — | 425 | 61.0 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 509 | 456 | 517 | — | 512 | 61.3 |
| rtk jest | — | — | — | — | skipped: jest not installed | — | — | — | — | — | — |
| raw npm test | 2 | 559 | 561 | — | 100% | 385 | 353 | 399 | — | 391 | 61.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 141 | 183 | — | 4/4 PNGs | 1,048 | 974 | 1,080 | — | 2,562 | 118.9 |
| agent-browser (12 calls) ¹ | 113 | 176 | 289 | — | 4/4 PNGs | 1,334 | 1,276 | 1,345 | — | 3,331 | 128.9 |
| agent-browser batch (1 call) | 119 | 176 | 295 | — | 4/4 PNGs | 1,194 | 1,145 | 1,205 | — | 3,341 | 127.3 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 705 | 642 | 715 | — | 2,081 | 79.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 917 | 841 | 940 | — | 2,378 | 96.7 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 974 | 954 | 989 | — | 3,103 | 107.9 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 938 | 898 | 947 | — | 2,866 | 99.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 189 | 126 | 193 | — | 50.0 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 685 | 674 | 698 | — | 1,888 | 77.7 |
| agent-browser (4 calls) | 32 | 161 | 193 | — | 100% | 991 | 904 | 993 | — | 3,119 | 105.6 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 951 | 855 | 956 | — | 2,844 | 101.1 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 734 | 672 | 754 | — | 1,791 | 79.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 995 | 965 | 1,019 | — | 3,038 | 108.7 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 958 | 875 | 1,042 | — | 3,034 | 94.8 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 917 | 757 | 951 | — | 2,262 | 117.3 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,005 | 951 | 1,042 | — | 3,106 | 107.8 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 944 | 905 | 962 | — | 3,062 | 107.7 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 19.7 | 20.4 |
| console | 18.2 | 21.5 |
| screenshot #card | 79.3 | 90.7 |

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
