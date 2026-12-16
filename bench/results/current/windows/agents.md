# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.29; commit: 773de2b + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 24.6 | 21.5 | 26.2 | — | 24.6 | 1.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 24.0 | 19.0 | 25.4 | — | 22.3 | 1.9 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 61.7 | 58.9 | 64.1 | 2.6× | 64.7 | 3.2 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 196 | 184 | 202 | — | 121 | 6.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 131 | 122 | 139 | 5.5× | 129 | 6.0 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 21.0 | 19.4 | 22.0 | 0.9× | 29.0 | 3.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 16.1 | 15.7 | 17.5 | — | 11.2 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 15.9 | 15.2 | 17.2 | — | 17.9 | 1.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 41.2 | 38.3 | 42.2 | — | 29.0 | 3.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 43.8 | 38.3 | 45.3 | — | 24.6 | 2.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 41.7 | 39.7 | 47.7 | — | 22.3 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 15.0 | 12.5 | 16.0 | — | 11.2 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 43.5 | 37.3 | 44.7 | — | 17.9 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 40.2 | 35.9 | 42.7 | — | 17.9 | 2.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 68.4 | 57.8 | 74.6 | — | 60.3 | 2.3 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 71.0 | 61.7 | 96.4 | 1.0× | 67.0 | 2.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 49.2 | 42.9 | 77.9 | 0.7× | 44.6 | 2.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 107 | 85.2 | 115 | 1.6× | 69.2 | 2.6 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 82.2 | 70.2 | 95.3 | — | 114 | 2.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 47.9 | 43.2 | 51.4 | 0.6× | 44.6 | 2.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 87.9 | 83.6 | 110 | 1.1× | 69.2 | 2.7 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 59.5 | 52.1 | 62.1 | — | 62.5 | 3.3 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 59.0 | 50.0 | 202 | 1.0× | 64.7 | 3.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 40.3 | 35.9 | 50.1 | 0.7× | 40.2 | 3.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 123 | 116 | 139 | — | 103 | 3.3 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 52.2 | 47.0 | 58.0 | — | 49.1 | 5.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 128 | 93.1 | 208 | — | 62.5 | 5.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 96.7 | 91.7 | 108 | — | 78.1 | 5.9 |
| rtk summary | 7 | 121 | 128 | — | 57% | 121 | 107 | 146 | — | 118 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 36.0 | 33.7 | 39.6 | — | 31.2 | 5.9 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 57.4 | 53.9 | 58.6 | — | 297 | 4.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 51.3 | 46.5 | 55.9 | — | 337 | 3.8 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 112 | 106 | 119 | — | 350 | 4.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,039 | 991 | 1,042 | — | 931 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 964 | 887 | 983 | — | 893 | 6.1 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 52.3 | 45.8 | 56.3 | 1.0× | 326 | 4.6 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 17.4 | 16.8 | 17.6 | — | 13.4 | 2.5 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 17.0 | 16.2 | 19.3 | — | 8.9 | 2.4 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 38.9 | 37.3 | 41.1 | — | 20.1 | 3.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 39.1 | 37.0 | 47.5 | — | 35.7 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 37.2 | 34.5 | 37.9 | — | 22.3 | 2.8 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 15.4 | 12.5 | 17.5 | — | 6.7 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 39.5 | 33.4 | 43.6 | — | 24.6 | 2.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 39.0 | 31.1 | 42.0 | — | 20.1 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 61.5 | 55.7 | 65.2 | — | 69.2 | 12.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 66.6 | 58.9 | 99.6 | 1.1× | 112 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 51.1 | 43.6 | 53.1 | 0.8× | 82.6 | 12.6 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 86.3 | 81.6 | 98.9 | 1.4× | 93.8 | 12.6 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 97.8 | 85.5 | 99.7 | — | 199 | 12.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 69.3 | 58.1 | 76.2 | 0.7× | 73.7 | 12.6 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 114 | 102 | 132 | 1.2× | 165 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 71.8 | 67.9 | 72.6 | — | 55.8 | 5.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 70.9 | 67.9 | 73.1 | 1.0× | 60.3 | 5.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 46.3 | 41.0 | 48.1 | 0.6× | 58.0 | 5.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 146 | 145 | 199 | — | 121 | 5.9 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 60.9 | 56.9 | 64.2 | — | 60.3 | 5.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 106 | 101 | 254 | — | 71.4 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 107 | 101 | 112 | — | 78.1 | 6.0 |
| rtk summary | 7 | 131 | 138 | — | 57% | 420 | 389 | 448 | — | 395 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 39.8 | 36.7 | 41.2 | — | 35.7 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 134 | 142 | — | 100% | 1,039 | 1,003 | 1,060 | — | 988 | 46.5 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 1,116 | 1,072 | 1,251 | — | 1,044 | 45.8 |
| raw pytest | 4 | 448 | 452 | — | 100% | 1,020 | 979 | 1,035 | — | 991 | 46.2 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 136 | 142 | — | 100% | 132 | 124 | 133 | — | 144 | 3.3 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 174 | 166 | 187 | — | 194 | 4.4 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 111 | 104 | 117 | — | 128 | 3.3 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 730 | 708 | 739 | — | 1,541 | 228.9 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 736 | 721 | 741 | — | 1,438 | 228.9 |
| raw tsc | 5 | 80 | 85 | — | 100% | 717 | 703 | 851 | — | 1,481 | 229.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 293 | 286 | 300 | — | 403 | 87.2 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 344 | 337 | 350 | — | 419 | 88.1 |
| raw eslint | 2 | 163 | 165 | — | 100% | 268 | 265 | 271 | — | 331 | 87.2 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | — | 100% | 983 | 945 | 995 | — | 5,722 | 140.4 |
| rtk vitest ¹ | 5 | 51 | 56 | — | 0% | 1,028 | 989 | 1,033 | — | 5,519 | 139.3 |
| raw vitest | 3 | 720 | 723 | — | 100% | 968 | 803 | 976 | — | 5,716 | 140.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 175 | 181 | — | 100% | 1,748 | 1,572 | 1,759 | — | 16,822 | 118.7 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 1,815 | 1,646 | 1,932 | — | 16,281 | 118.6 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 1,709 | 1,588 | 1,769 | — | 16,303 | 118.6 |
| rtk jest | 3 | 1,700 | 1,703 | — | 100% | 1,388 | 1,305 | 1,447 | — | 15,716 | 118.2 |
| raw npm test | 2 | 563 | 565 | — | 100% | 1,678 | 1,529 | 1,683 | — | 15,844 | 118.5 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | — | 4/4 PNGs | 1,061 | 998 | 1,214 | — | 2,391 | 115.5 |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | — | 4/4 PNGs | 1,313 | 1,251 | 1,384 | — | 3,497 | 131.6 |
| agent-browser batch (1 call) | 119 | 180 | 299 | — | 4/4 PNGs | 1,292 | 1,170 | 1,611 | — | 3,306 | 131.2 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 741 | 712 | 827 | — | 1,959 | 81.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,051 | 951 | 1,071 | — | 2,494 | 100.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,202 | 1,173 | 1,231 | — | 3,481 | 111.0 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,074 | 924 | 1,122 | — | 3,150 | 112.9 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 139 | 134 | 139 | — | 59.4 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 710 | 698 | 710 | — | 2,044 | 77.2 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 1,233 | 994 | 1,258 | — | 3,275 | 134.8 |
| agent-browser batch (1 call) | 34 | 163 | 197 | — | 100% | 921 | 889 | 924 | — | 2,794 | 60.4 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 728 | 579 | 847 | — | 1,859 | 102.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 985 | 921 | 997 | — | 2,978 | 109.0 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,010 | 861 | 1,064 | — | 2,862 | 109.7 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 928 | 770 | 958 | — | 2,531 | 118.6 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,112 | 1,020 | 1,160 | — | 3,409 | 114.1 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,018 | 813 | 1,136 | — | 3,316 | 106.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 28.2 | 30.0 |
| console | 24.9 | 28.3 |
| screenshot #card | 46.4 | 53.8 |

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
