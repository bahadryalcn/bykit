# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.28; commit: 9d40e5b + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 29.0 | 24.6 | 30.9 | — | 24.6 | 1.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 27.1 | 23.2 | 30.4 | — | 31.2 | 1.9 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 69.9 | 62.1 | 221 | 2.6× | 91.5 | 3.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 314 | 234 | 370 | — | 172 | 6.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 178 | 139 | 293 | 6.6× | 129 | 6.0 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 25.5 | 23.9 | 71.6 | 0.9× | 31.2 | 3.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 20.8 | 17.2 | 24.4 | — | 11.2 | 1.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 19.7 | 19.0 | 21.3 | — | 11.2 | 1.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 46.5 | 41.3 | 59.4 | — | 37.9 | 2.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 48.6 | 43.5 | 50.0 | — | 26.8 | 2.8 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 44.0 | 40.9 | 60.8 | — | 22.3 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 17.3 | 16.7 | 19.6 | — | 4.5 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 42.8 | 40.1 | 43.9 | — | 22.3 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 47.5 | 43.0 | 55.2 | — | 33.5 | 2.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 84.5 | 77.1 | 213 | — | 116 | 2.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 61.9 | 59.4 | 65.6 | 0.7× | 55.8 | 2.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 114 | 99.4 | 127 | 1.3× | 105 | 2.6 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 116 | 101 | 241 | — | 174 | 2.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 73.2 | 69.2 | 88.0 | 0.6× | 91.5 | 2.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 127 | 117 | 137 | 1.1× | 91.5 | 2.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 125 | 90.9 | 228 | — | 196 | 3.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 77.9 | 59.1 | 154 | 0.6× | 64.7 | 3.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 325 | 170 | 404 | — | 248 | 3.3 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 60.9 | 58.2 | 65.2 | — | 46.9 | 5.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 102 | 96.9 | 103 | — | 71.4 | 5.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 105 | 93.5 | 108 | — | 67.0 | 5.9 |
| rtk summary | 7 | 121 | 128 | — | 57% | 130 | 111 | 233 | — | 105 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 42.0 | 38.6 | 45.1 | — | 31.2 | 5.9 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 74.9 | 67.4 | 92.6 | — | 386 | 4.5 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 74.0 | 56.4 | 173 | — | 304 | 4.8 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 176 | 161 | 190 | — | 433 | 4.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,455 | 1,316 | 1,614 | — | 1,290 | 8.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,323 | 1,222 | 1,514 | — | 1,230 | 6.1 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 59.4 | 53.8 | 200 | 0.8× | 350 | 4.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 28.4 | 23.6 | 55.4 | — | 17.9 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 28.2 | 21.2 | 36.1 | — | 15.6 | 2.4 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 89.7 | 62.6 | 211 | — | 33.5 | 3.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 83.3 | 62.1 | 177 | — | 29.0 | 3.4 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 81.3 | 68.4 | 152 | — | 37.9 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 24.9 | 18.9 | 47.7 | — | 15.6 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 65.2 | 56.7 | 82.2 | — | 33.5 | 2.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 64.9 | 55.3 | 72.6 | — | 33.5 | 2.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 206 | 125 | 342 | — | 158 | 12.7 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 148 | 104 | 168 | 0.7× | 136 | 12.6 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 276 | 195 | 286 | 1.3× | 183 | 12.6 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 198 | 176 | 317 | — | 355 | 13.3 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 138 | 119 | 153 | 0.7× | 125 | 12.6 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 313 | 207 | 344 | 1.6× | 263 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 124 | 103 | 213 | — | 212 | 5.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 85.3 | 73.2 | 104 | 0.7× | 87.1 | 5.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 377 | 232 | 433 | — | 270 | 5.9 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 98.5 | 90.3 | 206 | — | 91.5 | 5.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 153 | 120 | 191 | — | 129 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 193 | 143 | 299 | — | 154 | 5.9 |
| rtk summary | 7 | 131 | 138 | — | 57% | 568 | 449 | 809 | — | 518 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 64.2 | 54.6 | 74.6 | — | 58.0 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 135 | 143 | — | 100% | 1,168 | 1,121 | 1,190 | — | 1,109 | 45.8 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 1,191 | 1,082 | 1,307 | — | 1,100 | 45.8 |
| raw pytest | 4 | 450 | 454 | — | 100% | 1,161 | 1,094 | 1,239 | — | 1,122 | 45.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 137 | 143 | — | 100% | 129 | 111 | 141 | — | 128 | 3.3 |
| rtk cargo test | 4 | 216 | 220 | — | 100% | 196 | 180 | 205 | — | 153 | 4.3 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 104 | 93.7 | 108 | — | 109 | 3.3 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,293 | 808 | 3,094 | — | 1,834 | 228.9 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,131 | 833 | 2,683 | — | 1,869 | 229.7 |
| raw tsc | 5 | 80 | 85 | — | 100% | 2,300 | 768 | 2,534 | — | 1,972 | 229.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 447 | 431 | 526 | — | 525 | 87.0 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 607 | 480 | 671 | — | 575 | 87.4 |
| raw eslint | 2 | 169 | 171 | — | 100% | 445 | 405 | 596 | — | 497 | 87.7 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | — | 100% | 1,260 | 1,013 | 1,470 | — | 6,541 | 140.4 |
| rtk vitest ¹ | 5 | 53 | 58 | — | 0% | 1,426 | 1,168 | 2,017 | — | 6,816 | 139.2 |
| raw vitest | 3 | 724 | 727 | — | 100% | 1,308 | 1,148 | 1,502 | — | 6,550 | 141.0 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 176 | 182 | — | 100% | 3,326 | 2,812 | 4,004 | — | 18,616 | 118.9 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 2,973 | 2,491 | 3,309 | — | 18,316 | 117.8 |
| rtk test npm test | 5 | 104 | 109 | — | 57% | 3,340 | 2,692 | 4,049 | — | 19,328 | 118.4 |
| rtk jest | 3 | 1,707 | 1,710 | — | 100% | 3,104 | 2,525 | 4,087 | — | 18,962 | 118.7 |
| raw npm test | 2 | 558 | 560 | — | 100% | 3,268 | 2,348 | 3,599 | — | 18,622 | 118.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 144 | 186 | — | 4/4 PNGs | 1,344 | 1,225 | 1,384 | — | 3,006 | 114.0 |
| agent-browser (12 calls) ¹ | 113 | 188 | 301 | — | 4/4 PNGs | 2,362 | 1,835 | 2,365 | — | 4,153 | 128.8 |
| agent-browser batch (1 call) | 119 | 188 | 307 | — | 4/4 PNGs | 1,445 | 1,300 | 1,750 | — | 3,616 | 124.2 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,106 | 888 | 1,292 | — | 2,013 | 84.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,473 | 1,128 | 1,510 | — | 2,734 | 102.0 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,528 | 1,255 | 1,747 | — | 3,669 | 110.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,207 | 1,025 | 1,286 | — | 3,375 | 108.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 187 | 138 | 268 | — | 50.0 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 911 | 817 | 1,289 | — | 1,903 | 43.6 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 1,584 | 1,267 | 1,599 | — | 3,731 | 115.7 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 1,479 | 1,176 | 1,940 | — | 3,141 | 107.4 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,031 | 763 | 1,077 | — | 1,862 | 59.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,446 | 1,276 | 2,465 | — | 4,094 | 109.1 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,664 | 1,013 | 1,796 | — | 3,306 | 60.5 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 983 | 807 | 1,002 | — | 2,238 | 103.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,876 | 1,041 | 1,992 | — | 3,500 | 106.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,143 | 836 | 1,185 | — | 3,238 | 106.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 26.8 | 27.8 |
| console | 34.4 | 37.7 |
| screenshot #card | 54.7 | 60.8 |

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
