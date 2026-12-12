# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.22; commit: c77e3d8 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 19.3 | 18.3 | 21.8 | — | 17.9 | 2.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 20.9 | 16.3 | 22.0 | — | 35.7 | 3.2 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 41.9 | 38.2 | 54.3 | 2.0× | 37.9 | 3.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 138 | 132 | 143 | — | 114 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 120 | 114 | 125 | 5.7× | 116 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 19.1 | 17.4 | 19.4 | 0.9× | 51.3 | 3.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 17.5 | 16.8 | 18.3 | — | 15.6 | 4.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 17.9 | 16.9 | 18.5 | — | 20.1 | 4.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 26.1 | 22.5 | 26.6 | — | 33.5 | 2.6 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 24.9 | 23.2 | 26.8 | — | 17.9 | 2.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 23.6 | 22.4 | 28.3 | — | 20.1 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 10.8 | 9.8 | 15.3 | — | 6.7 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 25.6 | 23.5 | 26.1 | — | 20.1 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 24.4 | 22.7 | 29.4 | — | 17.9 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 57.6 | 56.6 | 103 | — | 78.1 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 44.1 | 41.0 | 47.1 | 0.8× | 42.4 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 73.3 | 67.1 | 76.3 | 1.3× | 69.2 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 61.1 | 57.9 | 67.1 | — | 93.8 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 47.3 | 43.5 | 49.3 | 0.8× | 42.4 | 2.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 74.7 | 70.9 | 75.4 | 1.2× | 87.1 | 2.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 40.8 | 38.6 | 45.7 | — | 71.4 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 30.4 | 27.9 | 32.3 | 0.7× | 22.3 | 3.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 94.4 | 89.1 | 113 | — | 91.5 | 3.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 44.1 | 41.6 | 46.4 | — | 49.1 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 60.3 | 57.1 | 62.1 | — | 60.3 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 59.2 | 57.4 | 63.9 | — | 49.1 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 94.8 | 81.9 | 115 | — | 93.8 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 31.5 | 29.2 | 32.6 | — | 31.2 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 52.4 | 51.8 | 63.8 | — | 357 | 5.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 51.1 | 46.4 | 51.5 | — | 406 | 5.7 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 86.0 | 74.4 | 129 | — | 357 | 4.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,010 | 986 | 1,062 | — | 984 | 8.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,000 | 944 | 1,060 | — | 926 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 51.8 | 48.3 | 56.0 | 1.0× | 317 | 4.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 19.7 | 18.6 | 20.5 | — | 15.6 | 5.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 19.2 | 18.1 | 22.0 | — | 17.9 | 5.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 24.0 | 22.7 | 24.5 | — | 20.1 | 3.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 27.6 | 23.5 | 66.5 | — | 24.6 | 3.4 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 22.4 | 21.2 | 26.0 | — | 13.4 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 9.3 | 8.6 | 9.9 | — | 8.9 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 25.0 | 20.5 | 67.6 | — | 13.4 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 22.5 | 20.4 | 23.1 | — | 15.6 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 60.5 | 55.2 | 169 | — | 96.0 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 50.9 | 40.3 | 70.7 | 0.8× | 112 | 12.4 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 73.3 | 67.0 | 118 | 1.2× | 107 | 12.4 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 77.7 | 68.4 | 101 | — | 154 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 54.6 | 53.9 | 59.7 | 0.7× | 93.8 | 12.4 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 83.5 | 77.1 | 87.5 | 1.1× | 87.1 | 12.4 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 43.5 | 39.6 | 43.9 | — | 55.8 | 5.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 30.5 | 28.8 | 33.7 | 0.7× | 29.0 | 5.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 91.5 | 83.8 | 138 | — | 100 | 5.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 53.5 | 45.7 | 57.0 | — | 55.8 | 5.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 62.8 | 59.0 | 65.6 | — | 51.3 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 66.1 | 60.2 | 70.8 | — | 62.5 | 5.8 |
| rtk summary | 7 | 131 | 138 | — | 57% | 392 | 363 | 397 | — | 382 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 33.5 | 29.6 | 34.0 | — | 35.7 | 5.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 133 | 141 | — | 100% | 982 | 966 | 1,041 | — | 966 | 40.4 |
| rtk pytest | 3 | 193 | 196 | — | 100% | 991 | 959 | 998 | — | 956 | 40.3 |
| raw pytest | 4 | 449 | 453 | — | 100% | 985 | 896 | 994 | — | 912 | 40.2 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 136 | 142 | — | 100% | 92.8 | 81.6 | 99.6 | — | 116 | 3.2 |
| rtk cargo test | 4 | 217 | 221 | — | 100% | 108 | 104 | 108 | — | 169 | 4.2 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 74.6 | 72.9 | 81.5 | — | 96.9 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 588 | 581 | 614 | — | 1,300 | 228.7 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 603 | 582 | 608 | — | 1,291 | 228.5 |
| raw tsc | 5 | 80 | 85 | — | 100% | 574 | 557 | 613 | — | 1,228 | 229.0 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 276 | 272 | 276 | — | 281 | 85.7 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 296 | 287 | 297 | — | 375 | 88.1 |
| raw eslint | 2 | 166 | 168 | — | 100% | 275 | 262 | 276 | — | 312 | 87.8 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | — | 100% | 757 | 736 | 768 | — | 5,956 | 138.1 |
| rtk vitest ¹ | 5 | 52 | 57 | — | 0% | 795 | 760 | 796 | — | 5,834 | 138.7 |
| raw vitest | 3 | 721 | 724 | — | 100% | 758 | 740 | 768 | — | 5,891 | 138.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 174 | 180 | — | 100% | 2,005 | 1,882 | 2,031 | — | 21,175 | 118.7 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 1,968 | 1,885 | 1,979 | — | 21,591 | 118.4 |
| rtk test npm test | 5 | 103 | 108 | — | 57% | 1,923 | 1,860 | 1,943 | — | 21,291 | 118.2 |
| rtk jest | 3 | 1,899 | 1,902 | — | 100% | 1,632 | 1,557 | 1,664 | — | 20,944 | 118.1 |
| raw npm test | 2 | 558 | 560 | — | 100% | 1,876 | 1,821 | 1,927 | — | 21,434 | 118.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 143 | 185 | — | 4/4 PNGs | 800 | 777 | 849 | — | 2,331 | 118.2 |
| agent-browser (12 calls) ¹ | 113 | 184 | 297 | — | 4/4 PNGs | 1,125 | 1,093 | 1,137 | — | 3,028 | 125.7 |
| agent-browser batch (1 call) | 119 | 184 | 303 | — | 4/4 PNGs | 1,038 | 1,019 | 1,062 | — | 3,069 | 125.1 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 415 | 396 | 418 | — | 1,569 | 43.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 572 | 549 | 583 | — | 1,853 | 59.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 806 | 754 | 814 | — | 2,834 | 112.8 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 754 | 734 | 795 | — | 2,681 | 94.9 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 128 | 121 | 170 | — | 75.0 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 418 | 405 | 425 | — | 1,525 | 43.4 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 654 | 584 | 655 | — | 2,441 | 52.0 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 555 | 532 | 640 | — | 2,388 | 43.5 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 411 | 406 | 417 | — | 1,562 | 43.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 603 | 593 | 612 | — | 2,338 | 53.4 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 574 | 535 | 598 | — | 2,244 | 48.2 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 774 | 682 | 791 | — | 2,084 | 121.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 937 | 867 | 946 | — | 2,981 | 105.7 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 826 | 806 | 845 | — | 2,869 | 99.2 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 18.5 | 20.8 |
| console | 16.5 | 19.7 |
| screenshot #card | 37.2 | 42.4 |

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
