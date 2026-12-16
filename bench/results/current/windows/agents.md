# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.30; commit: 11015bf + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 23.9 | 21.9 | 24.9 | — | 20.1 | 1.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 24.2 | 23.6 | 27.6 | — | 31.2 | 2.0 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 60.5 | 56.7 | 60.8 | 2.5× | 46.9 | 3.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 192 | 184 | 194 | — | 112 | 6.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 140 | 123 | 228 | 5.8× | 141 | 6.0 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 22.6 | 20.9 | 22.7 | 0.9× | 69.2 | 3.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 17.1 | 16.2 | 24.5 | — | 11.2 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 15.9 | 14.0 | 173 | — | 11.2 | 1.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 40.6 | 37.8 | 199 | — | 17.9 | 2.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 39.1 | 33.0 | 41.6 | — | 22.3 | 2.8 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 39.2 | 35.7 | 53.0 | — | 15.6 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 14.2 | 13.7 | 18.9 | — | 11.2 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 38.2 | 33.1 | 39.1 | — | 24.6 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 37.3 | 36.2 | 38.3 | — | 17.9 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 49.4 | 45.2 | 50.5 | — | 31.2 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 46.3 | 43.2 | 49.8 | 0.9× | 33.5 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 48.0 | 45.6 | 49.7 | 1.0× | 40.2 | 2.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 87.5 | 85.7 | 93.8 | 1.8× | 62.5 | 2.6 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 56.7 | 48.9 | 59.6 | — | 69.2 | 2.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 49.3 | 46.7 | 50.0 | 0.9× | 42.4 | 2.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 95.5 | 89.4 | 102 | 1.7× | 71.4 | 2.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 53.6 | 41.9 | 249 | — | 75.9 | 3.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 57.1 | 39.3 | 220 | 1.1× | 69.2 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 55.6 | 38.9 | 61.6 | 1.0× | 37.9 | 3.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 171 | 134 | 336 | — | 145 | 3.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 59.1 | 56.9 | 61.5 | — | 51.3 | 5.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 106 | 99.6 | 119 | — | 64.7 | 5.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 116 | 96.6 | 264 | — | 69.2 | 5.9 |
| rtk summary | 7 | 121 | 128 | — | 57% | 153 | 128 | 236 | — | 114 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 43.1 | 37.2 | 47.9 | — | 35.7 | 5.9 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 66.5 | 56.5 | 71.2 | — | 393 | 4.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 59.1 | 54.6 | 65.1 | — | 359 | 4.3 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 124 | 115 | 130 | — | 377 | 4.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,137 | 1,056 | 1,268 | — | 1,078 | 8.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,071 | 966 | 1,154 | — | 1,049 | 6.1 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 59.2 | 53.8 | 60.1 | 1.0× | 417 | 4.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 21.9 | 17.0 | 23.8 | — | 13.4 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 20.7 | 18.8 | 25.1 | — | 8.9 | 2.4 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 43.6 | 38.2 | 48.6 | — | 26.8 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 47.7 | 41.1 | 55.2 | — | 26.8 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 44.5 | 39.8 | 51.4 | — | 33.5 | 2.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 17.5 | 14.8 | 23.7 | — | 11.2 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 41.5 | 37.7 | 49.5 | — | 37.9 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 45.7 | 41.5 | 47.3 | — | 22.3 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 68.8 | 65.2 | 272 | — | 100 | 12.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 71.2 | 65.7 | 72.0 | 1.0× | 129 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 69.0 | 59.0 | 72.7 | 1.0× | 71.4 | 12.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 114 | 105 | 132 | 1.7× | 150 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 94.5 | 85.1 | 242 | — | 219 | 12.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 86.6 | 77.9 | 93.4 | 0.9× | 112 | 12.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 136 | 116 | 150 | 1.4× | 141 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 50.5 | 46.3 | 55.8 | — | 49.1 | 5.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 49.7 | 46.4 | 51.9 | 1.0× | 40.2 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 48.1 | 43.7 | 52.4 | 1.0× | 49.1 | 5.8 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 152 | 139 | 321 | — | 196 | 5.8 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 63.1 | 59.0 | 71.9 | — | 60.3 | 5.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 105 | 99.2 | 106 | — | 64.7 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 118 | 110 | 291 | — | 116 | 5.9 |
| rtk summary | 7 | 131 | 138 | — | 57% | 440 | 433 | 556 | — | 478 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 41.2 | 35.7 | 43.2 | — | 37.9 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 134 | 142 | — | 100% | 983 | 942 | 1,011 | — | 938 | 45.7 |
| rtk pytest | 3 | 189 | 192 | — | 100% | 1,149 | 1,079 | 1,149 | — | 1,128 | 45.7 |
| raw pytest | 4 | 448 | 452 | — | 100% | 965 | 941 | 966 | — | 978 | 46.1 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 136 | 142 | — | 100% | 299 | 146 | 313 | — | 206 | 3.2 |
| rtk cargo test | 4 | 216 | 220 | — | 100% | 182 | 173 | 183 | — | 191 | 4.3 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 113 | 103 | 117 | — | 125 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 782 | 737 | 817 | — | 1,456 | 229.2 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 750 | 722 | 957 | — | 1,594 | 228.7 |
| raw tsc | 5 | 80 | 85 | — | 100% | 699 | 682 | 713 | — | 1,456 | 229.1 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 298 | 297 | 304 | — | 388 | 87.2 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 352 | 324 | 355 | — | 391 | 87.8 |
| raw eslint | 2 | 163 | 165 | — | 100% | 289 | 259 | 293 | — | 344 | 87.0 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 155 | 162 | — | 100% | 1,028 | 904 | 1,057 | — | 5,934 | 140.5 |
| rtk vitest ¹ | 5 | 51 | 56 | — | 0% | 1,072 | 1,041 | 1,090 | — | 5,844 | 140.0 |
| raw vitest | 3 | 720 | 723 | — | 100% | 1,050 | 1,013 | 1,052 | — | 5,966 | 140.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 175 | 181 | — | 100% | 1,699 | 1,666 | 1,757 | — | 15,809 | 119.1 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 1,740 | 1,676 | 1,740 | — | 15,553 | 118.6 |
| rtk test npm test | 5 | 104 | 109 | — | 57% | 1,758 | 1,561 | 1,807 | — | 15,884 | 118.6 |
| rtk jest | 3 | 1,701 | 1,704 | — | 100% | 1,447 | 1,316 | 1,665 | — | 15,784 | 118.1 |
| raw npm test | 2 | 558 | 560 | — | 100% | 1,760 | 1,429 | 1,892 | — | 15,938 | 118.5 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | — | 4/4 PNGs | 981 | 900 | 1,037 | — | 2,284 | 115.1 |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | — | 4/4 PNGs | 1,319 | 1,287 | 1,404 | — | 3,406 | 129.0 |
| agent-browser batch (1 call) | 119 | 180 | 299 | — | 4/4 PNGs | 1,147 | 1,069 | 1,277 | — | 3,131 | 129.0 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 667 | 600 | 684 | — | 1,775 | 83.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 926 | 871 | 1,007 | — | 2,422 | 100.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,112 | 953 | 1,497 | — | 3,303 | 111.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,058 | 887 | 1,098 | — | 3,138 | 100.5 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 170 | 132 | 276 | — | 62.5 | 3.6 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 783 | 677 | 798 | — | 2,025 | 101.9 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 1,046 | 924 | 1,133 | — | 3,206 | 107.1 |
| agent-browser batch (1 call) | 34 | 160 | 194 | — | 100% | 869 | 836 | 1,035 | — | 2,634 | 102.5 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 675 | 620 | 692 | — | 1,841 | 60.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,117 | 1,018 | 1,273 | — | 3,456 | 111.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,029 | 956 | 1,043 | — | 3,022 | 99.2 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 751 | 724 | 908 | — | 2,106 | 102.4 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,767 | 1,085 | 1,802 | — | 3,912 | 138.4 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 948 | 864 | 1,068 | — | 2,825 | 59.4 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 28.3 | 28.5 |
| console | 26.5 | 30.0 |
| screenshot #card | 50.9 | 53.3 |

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
