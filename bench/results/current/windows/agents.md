# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 2025Server; machine: AMD64; logical CPUs: 4; bykit: bykit 0.4.36; commit: cf7952f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.2; python: 3.12.10; node: v22.24.0; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 18.5 | 15.9 | 19.0 | — | 17.9 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 16.9 | 16.4 | 18.1 | — | 26.8 | 1.7 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 50.9 | 49.3 | 51.4 | 3.0× | 51.3 | 2.8 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 203 | 195 | 211 | — | 127 | 6.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 139 | 131 | 139 | 8.2× | 114 | 6.4 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 17.1 | 16.5 | 17.7 | 1.0× | 20.1 | 1.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 11.7 | 11.5 | 11.9 | — | 6.7 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 11.4 | 11.1 | 11.4 | — | 13.4 | 1.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 36.4 | 34.0 | 38.7 | — | 20.1 | 2.8 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 36.7 | 34.8 | 38.3 | — | 20.1 | 2.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 34.9 | 33.8 | 36.3 | — | 26.8 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 9.4 | 9.3 | 10.3 | — | 11.2 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 36.9 | 34.8 | 37.5 | — | 26.8 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 36.4 | 35.4 | 36.8 | — | 20.1 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 41.7 | 40.3 | 42.0 | — | 35.7 | 3.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 41.5 | 40.3 | 42.9 | 1.0× | 24.6 | 3.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 30.9 | 30.5 | 34.1 | 0.7× | 22.3 | 3.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 66.1 | 63.5 | 71.5 | 1.6× | 58.0 | 3.0 |

#### Change counts (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 54.4 | 52.6 | 56.6 | — | 93.8 | 3.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 35.6 | 34.7 | 36.2 | 0.7× | 33.5 | 3.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 71.7 | 68.6 | 78.4 | 1.3× | 64.7 | 3.0 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 39.8 | 38.3 | 41.2 | — | 37.9 | 4.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 38.4 | 37.8 | 39.1 | 1.0× | 46.9 | 4.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 27.7 | 26.3 | 28.1 | 0.7× | 22.3 | 4.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 92.3 | 91.6 | 94.0 | — | 78.1 | 4.0 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 38.7 | 37.3 | 39.7 | — | 40.2 | 5.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 80.4 | 75.2 | 84.2 | — | 44.6 | 5.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 86.5 | 80.8 | 88.2 | — | 49.1 | 5.6 |
| rtk summary | 7 | 123 | 130 | — | 57% | 113 | 108 | 124 | — | 103 | 5.6 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 24.3 | 23.7 | 25.0 | — | 17.9 | 5.6 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 90.6 | 84.1 | 135 | — | 266 | 2.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 87.9 | 77.2 | 89.7 | — | 259 | 2.6 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 177 | 163 | 227 | — | 400 | 3.4 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,165 | 1,110 | 1,225 | — | 1,092 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,103 | 1,032 | 1,142 | — | 1,040 | 6.7 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 105 | 96.6 | 117 | 1.2× | 337 | 2.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 13.4 | 13.0 | 13.6 | — | 15.6 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 13.1 | 12.5 | 13.4 | — | 11.2 | 2.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 40.0 | 37.1 | 41.8 | — | 17.9 | 3.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 41.2 | 37.3 | 42.8 | — | 17.9 | 3.4 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 36.8 | 35.0 | 40.3 | — | 17.9 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 9.7 | 9.2 | 9.8 | — | 11.2 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 39.5 | 33.2 | 41.4 | — | 20.1 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 34.2 | 33.2 | 37.2 | — | 17.9 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 59.9 | 57.4 | 60.4 | — | 91.5 | 13.1 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 58.3 | 57.6 | 59.1 | 1.0× | 91.5 | 13.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 49.4 | 48.4 | 51.0 | 0.8× | 78.1 | 13.1 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 85.5 | 83.0 | 92.8 | 1.4× | 118 | 13.1 |

#### Change counts (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 90.9 | 85.4 | 94.5 | — | 179 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 68.0 | 66.4 | 69.9 | 0.7× | 96.0 | 13.2 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 107 | 102 | 109 | 1.2× | 109 | 13.1 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 40.8 | 39.3 | 41.2 | — | 46.9 | 6.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 40.6 | 40.2 | 42.6 | 1.0× | 44.6 | 6.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 29.8 | 28.2 | 30.5 | 0.7× | 26.8 | 6.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 98.8 | 96.6 | 100 | — | 80.4 | 6.5 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 48.4 | 46.8 | 48.9 | — | 49.1 | 5.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 92.7 | 87.0 | 97.9 | — | 58.0 | 5.6 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 112 | 107 | 114 | — | 107 | 5.6 |
| rtk summary | 7 | 133 | 140 | — | 57% | 641 | 591 | 648 | — | 609 | 5.6 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 29.0 | 28.0 | 32.4 | — | 24.6 | 5.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 133 | 141 | — | 100% | 660 | 652 | 660 | — | 656 | 27.0 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 691 | 682 | 697 | — | 656 | 27.1 |
| raw pytest | 4 | 433 | 437 | — | 100% | 646 | 629 | 650 | — | 641 | 26.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 137 | 143 | — | 100% | 130 | 125 | 130 | — | 156 | 3.2 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 184 | 179 | 192 | — | 194 | 4.3 |
| raw cargo test | 2 | 3,014 | 3,016 | — | 100% | 116 | 115 | 116 | — | 166 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 208 | 195 | 210 | — | 238 | 114.0 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 191 | 186 | 205 | — | 231 | 113.6 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,489 | 1,472 | 1,512 | — | 3,441 | 130.3 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,528 | 1,485 | 1,533 | — | 3,534 | 129.8 |
| raw tsc | 5 | 80 | 85 | — | 100% | 1,482 | 1,457 | 1,483 | — | 3,491 | 130.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 396 | 389 | 404 | — | 475 | 79.6 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 435 | 432 | 435 | — | 497 | 79.8 |
| raw eslint | 2 | 169 | 171 | — | 100% | 385 | 378 | 392 | — | 478 | 79.4 |

#### Vitest: 30 test files, 3 failing

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 751 | 758 | — | 100% | 3,015 | 2,974 | 3,021 | — | 8,516 | 128.5 |
| rtk vitest ¹ | 5 | 51 | 56 | — | 0% | 3,068 | 2,980 | 3,080 | — | 8,488 | 128.1 |
| raw vitest | 3 | 1,458 | 1,461 | — | 100% | 2,986 | 2,971 | 2,990 | — | 8,438 | 128.5 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 176 | 182 | — | 100% | 1,935 | 1,892 | 1,956 | — | 4,438 | 113.1 |
| rtk npm test | 4 | 735 | 739 | — | 100% | 1,989 | 1,895 | 1,996 | — | 4,503 | 114.7 |
| rtk test npm test | 5 | 104 | 109 | — | 57% | 2,008 | 1,963 | 2,018 | — | 4,497 | 115.5 |
| rtk jest | 3 | 1,659 | 1,662 | — | 100% | 1,647 | 1,589 | 1,649 | — | 4,066 | 116.2 |
| raw npm test | 2 | 747 | 749 | — | 100% | 1,925 | 1,885 | 1,932 | — | 4,319 | 113.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 144 | 186 | — | 4/4 PNGs | 1,585 | 1,399 | 1,585 | — | 2,419 | 40.2 |
| agent-browser (12 calls) ¹ | 113 | 188 | 301 | — | 4/4 PNGs | 2,193 | 2,068 | 2,238 | — | 3,609 | 52.0 |
| agent-browser batch (1 call) | 119 | 188 | 307 | — | 4/4 PNGs | 2,064 | 1,966 | 2,145 | — | 3,362 | 52.0 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,266 | 1,086 | 1,289 | — | 2,141 | 38.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,597 | 1,565 | 1,672 | — | 2,256 | 37.4 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,965 | 1,812 | 1,971 | — | 3,441 | 52.2 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,868 | 1,776 | 1,926 | — | 3,153 | 54.5 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 121 | 121 | 122 | — | 50.0 | 2.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 142 | 169 | — | 100% | 1,341 | 1,211 | 1,836 | — | 2,194 | 39.0 |
| agent-browser (4 calls) | 32 | 156 | 188 | — | 100% | 2,035 | 1,912 | 2,085 | — | 3,359 | 54.1 |
| agent-browser batch (1 call) | 34 | 155 | 189 | — | 100% | 1,957 | 1,871 | 2,247 | — | 3,419 | 52.6 |

#### Accessibility tree of the whole page

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,459 | 1,248 | 2,472 | — | 2,328 | 40.1 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 2,236 | 1,955 | 4,355 | — | 3,516 | 51.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 2,888 | 1,934 | 2,912 | — | 3,488 | 52.3 |

#### Accessibility tree of one form

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,291 | 1,194 | 1,461 | — | 2,134 | 39.3 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,900 | 1,871 | 1,962 | — | 3,300 | 53.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 2,022 | 1,883 | 2,057 | — | 3,391 | 52.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 16.4 | 16.1 |
| console | 15.8 | 17.8 |
| screenshot #card | 47.0 | 53.1 |

#### Tasks only one side has a command for

**Windows x64, GitHub-hosted runner**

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
