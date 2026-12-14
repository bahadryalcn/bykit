# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.27; commit: 3f4949d + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 30.3 | 27.0 | 30.7 | — | 44.6 | 2.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 28.0 | 24.1 | 28.4 | — | 78.1 | 3.5 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 62.6 | 56.1 | 64.4 | 2.2× | 123 | 3.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 147 | 141 | 156 | — | 129 | 6.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 137 | 112 | 160 | 4.9× | 143 | 6.0 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 26.5 | 22.7 | 29.2 | 0.9× | 11.2 | 3.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 26.6 | 23.5 | 30.2 | — | 20.1 | 4.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 26.4 | 23.9 | 30.8 | — | 20.1 | 4.9 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 34.1 | 32.2 | 35.9 | — | 24.6 | 3.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 36.0 | 30.9 | 39.8 | — | 31.2 | 3.0 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 33.6 | 32.2 | 35.2 | — | 31.2 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 19.1 | 17.9 | 19.6 | — | 11.2 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 36.3 | 33.4 | 38.6 | — | 35.7 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 35.2 | 33.3 | 41.0 | — | 26.8 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 81.3 | 73.6 | 185 | — | 91.5 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 51.3 | 48.9 | 56.1 | 0.6× | 40.2 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 93.3 | 89.0 | 207 | 1.1× | 103 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 89.1 | 80.5 | 201 | — | 150 | 2.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 59.5 | 56.1 | 68.5 | 0.7× | 71.4 | 2.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 105 | 96.8 | 232 | 1.2× | 123 | 2.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 75.2 | 62.7 | 182 | — | 156 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 46.6 | 40.2 | 48.8 | 0.6× | 55.8 | 3.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 141 | 133 | 251 | — | 172 | 3.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 66.1 | 58.3 | 68.6 | — | 62.5 | 5.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 88.2 | 84.3 | 208 | — | 87.1 | 5.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 99.5 | 73.4 | 219 | — | 100 | 5.9 |
| rtk summary | 7 | 121 | 128 | — | 57% | 128 | 114 | 201 | — | 116 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 46.9 | 41.7 | 112 | — | 35.7 | 5.9 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 64.6 | 53.4 | 81.9 | — | 444 | 5.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 57.4 | 51.2 | 62.4 | — | 413 | 6.3 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 143 | 97.1 | 231 | — | 411 | 4.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,068 | 985 | 1,277 | — | 1,074 | 8.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,020 | 877 | 1,138 | — | 1,004 | 6.1 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 59.7 | 51.2 | 177 | 1.0× | 400 | 4.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 30.1 | 25.2 | 30.9 | — | 22.3 | 5.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 29.6 | 24.8 | 33.5 | — | 22.3 | 5.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 39.5 | 31.5 | 43.0 | — | 31.2 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 37.7 | 32.0 | 162 | — | 26.8 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 36.4 | 33.9 | 41.5 | — | 26.8 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 15.7 | 13.5 | 18.5 | — | 8.9 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 32.8 | 30.3 | 37.7 | — | 24.6 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 34.6 | 29.2 | 35.6 | — | 33.5 | 2.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 80.8 | 72.3 | 184 | — | 105 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 61.6 | 50.0 | 169 | 0.8× | 123 | 12.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 94.1 | 83.6 | 99.1 | 1.2× | 134 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 103 | 97.6 | 202 | — | 217 | 13.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 78.1 | 66.1 | 83.5 | 0.8× | 91.5 | 12.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 117 | 99.4 | 122 | 1.1× | 100 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 80.1 | 69.4 | 82.3 | — | 114 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 58.1 | 42.5 | 171 | 0.7× | 35.7 | 5.8 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 147 | 130 | 256 | — | 179 | 5.8 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 69.6 | 61.0 | 170 | — | 78.1 | 5.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 94.5 | 77.7 | 169 | — | 87.1 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 99.3 | 83.9 | 209 | — | 107 | 5.9 |
| rtk summary | 7 | 131 | 138 | — | 57% | 441 | 405 | 555 | — | 444 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 45.0 | 38.7 | 64.6 | — | 35.7 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 132 | 140 | — | 100% | 1,594 | 1,349 | 1,637 | — | 1,447 | 40.8 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 1,859 | 1,455 | 2,050 | — | 1,466 | 40.3 |
| raw pytest | 4 | 450 | 454 | — | 100% | 1,476 | 1,417 | 1,491 | — | 1,400 | 40.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 135 | 141 | — | 100% | 186 | 172 | 189 | — | 178 | 3.2 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 277 | 238 | 376 | — | 319 | 4.1 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 167 | 146 | 331 | — | 203 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 2,500 | 2,105 | 2,556 | — | 2,594 | 229.3 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 2,265 | 1,848 | 2,403 | — | 2,662 | 229.1 |
| raw tsc | 5 | 80 | 85 | — | 100% | 1,989 | 1,609 | 2,305 | — | 2,603 | 228.8 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 2,262 | 667 | 2,759 | — | 744 | 84.5 |
| rtk lint eslint | 5 | 107 | 112 | — | 100% | 1,455 | 1,035 | 2,672 | — | 684 | 85.7 |
| raw eslint | 2 | 169 | 171 | — | 100% | 1,098 | 733 | 2,013 | — | 631 | 85.3 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 153 | 160 | — | 100% | 1,736 | 1,599 | 1,885 | — | 8,712 | 140.9 |
| rtk vitest ¹ | 5 | 53 | 58 | — | 0% | 1,932 | 1,684 | 2,387 | — | 8,750 | 139.1 |
| raw vitest | 3 | 724 | 727 | — | 100% | 2,183 | 1,317 | 2,605 | — | 8,562 | 140.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 173 | 179 | — | 100% | 3,898 | 3,504 | 4,688 | — | 23,538 | 118.9 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 3,670 | 3,521 | 3,876 | — | 23,212 | 118.9 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 4,230 | 3,249 | 4,279 | — | 24,106 | 118.9 |
| rtk jest | 3 | 1,705 | 1,708 | — | 100% | 3,273 | 3,106 | 3,511 | — | 23,616 | 118.1 |
| raw npm test | 2 | 558 | 560 | — | 100% | 4,076 | 3,224 | 4,316 | — | 22,850 | 118.8 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 144 | 186 | — | 4/4 PNGs | 1,439 | 1,402 | 1,448 | — | 3,825 | 116.4 |
| agent-browser (12 calls) ¹ | 113 | 188 | 301 | — | 4/4 PNGs | 2,243 | 1,953 | 2,272 | — | 5,325 | 127.6 |
| agent-browser batch (1 call) | 119 | 188 | 307 | — | 4/4 PNGs | 1,732 | 1,544 | 1,771 | — | 4,894 | 126.3 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 930 | 833 | 940 | — | 2,600 | 90.1 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,185 | 1,149 | 1,263 | — | 2,975 | 60.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,604 | 1,264 | 2,028 | — | 4,456 | 109.3 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,283 | 1,207 | 1,300 | — | 3,922 | 107.9 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 151 | 139 | 164 | — | 81.2 | 3.6 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 790 | 762 | 805 | — | 2,416 | 103.0 |
| agent-browser (4 calls) | 32 | 160 | 192 | — | 100% | 1,257 | 1,065 | 1,483 | — | 3,719 | 106.5 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 1,065 | 960 | 1,069 | — | 3,172 | 86.4 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 761 | 742 | 825 | — | 2,212 | 104.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,291 | 991 | 1,494 | — | 3,662 | 109.6 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,014 | 928 | 1,042 | — | 3,034 | 60.3 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 812 | 758 | 948 | — | 2,434 | 103.6 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,221 | 1,105 | 1,268 | — | 3,828 | 109.0 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,082 | 865 | 1,139 | — | 3,134 | 106.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 27.5 | 28.4 |
| console | 26.2 | 27.8 |
| screenshot #card | 43.8 | 49.8 |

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
