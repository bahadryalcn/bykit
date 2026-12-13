# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.24; commit: 7d43b0f + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 25.7 | 24.6 | 111 | — | 35.7 | 2.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 24.8 | 22.9 | 26.3 | — | 24.6 | 3.3 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 57.0 | 48.8 | 59.8 | 2.3× | 62.5 | 3.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 141 | 139 | 226 | — | 143 | 6.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 124 | 118 | 129 | 5.0× | 123 | 6.0 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 22.9 | 21.0 | 24.5 | 0.9× | 29.0 | 3.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 24.5 | 23.8 | 26.7 | — | 26.8 | 4.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 25.8 | 23.2 | 26.7 | — | 15.6 | 4.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 34.2 | 30.8 | 35.4 | — | 33.5 | 2.8 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 32.1 | 30.8 | 34.9 | — | 26.8 | 3.0 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 32.0 | 30.1 | 35.4 | — | 24.6 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 16.4 | 15.0 | 19.0 | — | 8.9 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 35.7 | 29.4 | 38.3 | — | 24.6 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 35.7 | 33.3 | 36.1 | — | 22.3 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 72.5 | 68.7 | 165 | — | 80.4 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 55.1 | 49.6 | 57.8 | 0.8× | 42.4 | 2.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 100 | 89.7 | 170 | 1.4× | 73.7 | 2.6 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 147 | 76.0 | 182 | — | 145 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 66.9 | 59.0 | 155 | 0.5× | 67.0 | 2.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 101 | 91.1 | 108 | 0.7× | 103 | 2.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 87.2 | 66.3 | 165 | — | 145 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 67.9 | 46.2 | 135 | 0.8× | 51.3 | 3.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 141 | 129 | 147 | — | 150 | 3.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 61.1 | 58.6 | 62.7 | — | 53.6 | 5.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 81.1 | 76.2 | 85.1 | — | 75.9 | 5.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 83.3 | 73.4 | 147 | — | 87.1 | 5.9 |
| rtk summary | 7 | 121 | 128 | — | 57% | 118 | 109 | 215 | — | 118 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 41.9 | 38.1 | 42.2 | — | 31.2 | 5.9 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 63.3 | 60.5 | 70.5 | — | 348 | 5.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 54.3 | 50.6 | 68.0 | — | 395 | 6.4 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 122 | 106 | 143 | — | 402 | 4.4 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,148 | 984 | 1,293 | — | 1,031 | 8.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 990 | 933 | 1,153 | — | 953 | 6.1 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 57.7 | 51.5 | 71.4 | 1.1× | 350 | 4.6 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 26.9 | 25.1 | 27.6 | — | 17.9 | 5.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 25.9 | 25.0 | 27.4 | — | 17.9 | 5.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 39.6 | 37.7 | 40.0 | — | 26.8 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 42.4 | 38.6 | 44.7 | — | 26.8 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 38.4 | 36.2 | 39.8 | — | 20.1 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 16.3 | 14.7 | 16.7 | — | 6.7 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 39.4 | 37.0 | 40.4 | — | 24.6 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 39.5 | 38.4 | 41.5 | — | 17.9 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 79.1 | 72.6 | 120 | — | 84.8 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 68.2 | 61.1 | 162 | 0.9× | 98.2 | 12.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 120 | 102 | 123 | 1.5× | 127 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 140 | 113 | 208 | — | 277 | 13.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 100 | 73.9 | 224 | 0.7× | 121 | 12.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 143 | 133 | 257 | 1.0× | 136 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 75.6 | 68.1 | 176 | — | 129 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 48.4 | 44.5 | 53.5 | 0.6× | 33.5 | 5.8 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 152 | 141 | 239 | — | 150 | 5.8 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 70.3 | 61.6 | 153 | — | 67.0 | 5.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 112 | 102 | 124 | — | 100 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 112 | 109 | 123 | — | 91.5 | 5.9 |
| rtk summary | 7 | 131 | 138 | — | 57% | 455 | 407 | 467 | — | 438 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 41.8 | 39.6 | 46.0 | — | 42.4 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 134 | 142 | — | 100% | 1,240 | 1,195 | 1,325 | — | 1,228 | 45.7 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 1,328 | 1,211 | 1,334 | — | 1,225 | 45.7 |
| raw pytest | 4 | 448 | 452 | — | 100% | 1,261 | 1,134 | 1,275 | — | 1,197 | 45.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 134 | 140 | — | 100% | 184 | 130 | 207 | — | 156 | 3.2 |
| rtk cargo test | 4 | 216 | 220 | — | 100% | 174 | 159 | 177 | — | 144 | 4.3 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 114 | 99.4 | 176 | — | 144 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 774 | 694 | 794 | — | 1,509 | 228.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 754 | 720 | 759 | — | 1,506 | 229.6 |
| raw tsc | 5 | 80 | 85 | — | 100% | 697 | 654 | 703 | — | 1,444 | 228.6 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 332 | 305 | 332 | — | 384 | 87.6 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 440 | 338 | 457 | — | 450 | 87.3 |
| raw eslint | 2 | 163 | 165 | — | 100% | 309 | 269 | 323 | — | 347 | 87.8 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | — | 100% | 981 | 841 | 985 | — | 5,847 | 140.3 |
| rtk vitest ¹ | 5 | 51 | 56 | — | 0% | 919 | 884 | 989 | — | 5,966 | 139.1 |
| raw vitest | 3 | 720 | 723 | — | 100% | 799 | 763 | 958 | — | 6,006 | 138.8 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 174 | 180 | — | 100% | 1,921 | 1,625 | 2,122 | — | 19,559 | 118.3 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 2,026 | 1,568 | 2,211 | — | 19,456 | 118.1 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 1,980 | 1,796 | 2,024 | — | 19,406 | 118.1 |
| rtk jest | 3 | 1,700 | 1,703 | — | 100% | 1,537 | 1,420 | 1,590 | — | 19,500 | 118.3 |
| raw npm test | 2 | 558 | 560 | — | 100% | 1,842 | 1,788 | 1,850 | — | 19,731 | 118.5 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | — | 4/4 PNGs | 1,166 | 1,073 | 1,176 | — | 2,959 | 116.6 |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | — | 4/4 PNGs | 1,672 | 1,465 | 1,685 | — | 3,925 | 127.7 |
| agent-browser batch (1 call) | 119 | 180 | 299 | — | 4/4 PNGs | 1,390 | 1,277 | 1,498 | — | 3,731 | 124.8 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 758 | 726 | 789 | — | 2,097 | 90.0 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,001 | 963 | 1,062 | — | 2,703 | 103.2 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,153 | 1,095 | 1,181 | — | 3,412 | 109.0 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,009 | 942 | 1,033 | — | 3,275 | 106.2 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 145 | 138 | 230 | — | 90.6 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 750 | 672 | 750 | — | 2,094 | 80.3 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 1,076 | 1,046 | 1,083 | — | 3,450 | 111.8 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 983 | 857 | 993 | — | 3,006 | 107.2 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 889 | 774 | 946 | — | 2,588 | 100.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,170 | 1,122 | 1,305 | — | 3,691 | 108.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,069 | 1,017 | 1,070 | — | 3,425 | 107.6 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 925 | 869 | 948 | — | 2,312 | 119.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,065 | 1,001 | 1,471 | — | 3,494 | 110.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 974 | 886 | 1,009 | — | 3,009 | 99.7 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 29.6 | 31.5 |
| console | 29.3 | 32.5 |
| screenshot #card | 50.9 | 55.9 |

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
