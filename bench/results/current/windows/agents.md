# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.26; commit: 27f2f89 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 26.5 | 23.8 | 28.6 | — | 22.3 | 2.3 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 26.4 | 23.8 | 27.2 | — | 51.3 | 3.5 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 66.1 | 64.4 | 72.9 | 2.5× | 96.0 | 3.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 201 | 194 | 207 | — | 129 | 6.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 136 | 126 | 141 | 5.1× | 123 | 6.0 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 24.8 | 22.3 | 25.5 | 0.9× | 17.9 | 3.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 25.8 | 24.3 | 27.2 | — | 15.6 | 4.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 25.5 | 23.3 | 27.2 | — | 17.9 | 4.9 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 42.8 | 39.9 | 46.8 | — | 17.9 | 3.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 42.4 | 41.7 | 45.4 | — | 22.3 | 3.0 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 41.3 | 39.4 | 41.7 | — | 24.6 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 16.8 | 14.2 | 17.6 | — | 17.9 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 40.9 | 37.6 | 112 | — | 29.0 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 40.5 | 36.1 | 41.5 | — | 20.1 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 87.2 | 79.4 | 108 | — | 84.8 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 70.6 | 61.4 | 134 | 0.8× | 80.4 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 124 | 113 | 141 | 1.4× | 125 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 102 | 92.7 | 225 | — | 167 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 73.0 | 65.3 | 200 | 0.7× | 75.9 | 2.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 124 | 111 | 246 | 1.2× | 132 | 2.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 150 | 95.0 | 236 | — | 156 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 149 | 61.6 | 214 | 1.0× | 49.1 | 3.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 300 | 168 | 745 | — | 192 | 3.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 337 | 121 | 454 | — | 89.3 | 5.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 302 | 165 | 813 | — | 152 | 5.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 331 | 133 | 1,093 | — | 109 | 5.9 |
| rtk summary | 7 | 121 | 128 | — | 57% | 358 | 135 | 636 | — | 156 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 139 | 48.6 | 188 | — | 46.9 | 5.9 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 127 | 58.5 | 162 | — | 359 | 5.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 54.3 | 52.2 | 63.8 | — | 400 | 5.8 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 123 | 115 | 126 | — | 357 | 4.1 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,126 | 1,066 | 1,135 | — | 1,029 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 986 | 953 | 1,187 | — | 989 | 6.1 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 57.8 | 55.4 | 69.2 | 1.1× | 335 | 4.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 28.7 | 24.6 | 30.4 | — | 22.3 | 5.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 29.4 | 25.7 | 30.6 | — | 26.8 | 5.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 42.1 | 40.0 | 46.0 | — | 33.5 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 43.0 | 40.7 | 47.4 | — | 35.7 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 41.9 | 40.3 | 50.6 | — | 24.6 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 16.1 | 15.7 | 16.4 | — | 11.2 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 40.2 | 39.1 | 40.7 | — | 29.0 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 40.7 | 37.4 | 44.4 | — | 24.6 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 91.7 | 76.4 | 182 | — | 134 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 60.7 | 56.3 | 62.9 | 0.7× | 87.1 | 12.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 114 | 104 | 218 | 1.2× | 107 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 112 | 108 | 217 | — | 252 | 13.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 79.4 | 74.6 | 82.6 | 0.7× | 93.8 | 12.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 131 | 127 | 133 | 1.2× | 165 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 74.1 | 72.2 | 178 | — | 161 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 52.0 | 47.7 | 57.0 | 0.7× | 58.0 | 5.8 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 153 | 145 | 164 | — | 134 | 5.8 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 62.9 | 58.1 | 64.9 | — | 62.5 | 5.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 104 | 95.6 | 116 | — | 98.2 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 101 | 97.9 | 112 | — | 82.6 | 5.9 |
| rtk summary | 7 | 131 | 138 | — | 57% | 410 | 379 | 474 | — | 417 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 39.5 | 37.5 | 40.4 | — | 31.2 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 135 | 143 | — | 100% | 1,157 | 1,085 | 1,197 | — | 1,075 | 40.7 |
| rtk pytest | 3 | 193 | 196 | — | 100% | 1,208 | 1,105 | 1,274 | — | 1,091 | 40.8 |
| raw pytest | 4 | 448 | 452 | — | 100% | 1,145 | 979 | 1,183 | — | 1,066 | 40.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 138 | 144 | — | 100% | 300 | 125 | 345 | — | 166 | 3.2 |
| rtk cargo test | 4 | 217 | 221 | — | 100% | 180 | 170 | 185 | — | 166 | 4.2 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 105 | 101 | 112 | — | 116 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 693 | 675 | 699 | — | 1,406 | 229.3 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 742 | 698 | 835 | — | 1,456 | 229.3 |
| raw tsc | 5 | 80 | 85 | — | 100% | 664 | 662 | 688 | — | 1,428 | 229.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 318 | 303 | 326 | — | 344 | 87.7 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 364 | 345 | 387 | — | 375 | 88.1 |
| raw eslint | 2 | 163 | 165 | — | 100% | 292 | 281 | 312 | — | 325 | 87.2 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 155 | 162 | — | 100% | 1,003 | 901 | 1,077 | — | 6,262 | 140.3 |
| rtk vitest ¹ | 5 | 51 | 56 | — | 0% | 1,205 | 946 | 1,257 | — | 6,131 | 138.7 |
| raw vitest | 3 | 720 | 723 | — | 100% | 899 | 808 | 909 | — | 6,034 | 140.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 175 | 181 | — | 100% | 3,231 | 2,400 | 4,586 | — | 20,550 | 118.8 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 3,751 | 1,910 | 3,948 | — | 20,131 | 118.7 |
| rtk test npm test | 5 | 103 | 108 | — | 57% | 2,852 | 1,846 | 2,872 | — | 20,316 | 118.4 |
| rtk jest | 3 | 1,701 | 1,704 | — | 100% | 2,096 | 1,578 | 3,706 | — | 19,869 | 118.4 |
| raw npm test | 2 | 558 | 560 | — | 100% | 2,777 | 1,967 | 3,685 | — | 20,291 | 118.4 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | — | 4/4 PNGs | 1,188 | 1,160 | 1,264 | — | 2,997 | 115.8 |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | — | 4/4 PNGs | 1,529 | 1,445 | 1,952 | — | 4,119 | 128.0 |
| agent-browser batch (1 call) | 119 | 180 | 299 | — | 4/4 PNGs | 1,450 | 1,355 | 1,454 | — | 4,103 | 122.2 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 787 | 689 | 800 | — | 2,031 | 83.8 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 932 | 880 | 1,063 | — | 2,356 | 102.2 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,131 | 1,036 | 1,170 | — | 3,384 | 108.8 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,041 | 940 | 1,076 | — | 3,184 | 107.7 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 138 | 135 | 197 | — | 68.8 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 665 | 627 | 691 | — | 2,006 | 97.9 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 1,004 | 955 | 1,007 | — | 2,959 | 109.0 |
| agent-browser batch (1 call) | 34 | 160 | 194 | — | 100% | 878 | 865 | 939 | — | 2,866 | 60.4 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 749 | 715 | 754 | — | 2,062 | 80.1 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,112 | 1,029 | 1,119 | — | 3,138 | 107.1 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 994 | 944 | 1,029 | — | 3,088 | 107.0 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 932 | 839 | 999 | — | 2,356 | 118.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,062 | 1,008 | 1,065 | — | 3,256 | 109.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 969 | 892 | 1,012 | — | 2,903 | 100.6 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 26.1 | 27.0 |
| console | 23.3 | 27.8 |
| screenshot #card | 42.2 | 46.7 |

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
