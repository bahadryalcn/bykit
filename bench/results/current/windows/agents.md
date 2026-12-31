# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 2025Server; machine: AMD64; logical CPUs: 4; bykit: bykit 0.4.39; commit: 474b9e9; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.2; python: 3.12.10; node: v22.24.0; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 16.7 | 15.9 | 18.7 | — | 29.0 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 17.4 | 15.6 | 17.7 | — | 31.2 | 1.6 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 54.7 | 51.1 | 55.2 | 3.1× | 46.9 | 2.6 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 229 | 217 | 237 | — | 132 | 6.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 139 | 134 | 142 | 8.0× | 121 | 6.4 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 16.7 | 15.7 | 17.7 | 1.0× | 29.0 | 1.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 10.9 | 10.6 | 11.3 | — | 8.9 | 1.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.5 | 10.4 | 10.8 | — | 8.9 | 1.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 40.1 | 38.1 | 42.0 | — | 29.0 | 2.8 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 40.6 | 38.0 | 41.7 | — | 22.3 | 2.6 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 38.5 | 37.0 | 42.7 | — | 17.9 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 9.1 | 8.6 | 9.3 | — | 0.0 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 39.2 | 37.6 | 41.6 | — | 13.4 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 37.4 | 36.8 | 40.8 | — | 17.9 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 40.3 | 39.5 | 41.0 | — | 35.7 | 3.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 40.5 | 38.6 | 40.9 | 1.0× | 42.4 | 3.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 30.4 | 29.8 | 33.4 | 0.8× | 29.0 | 3.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 72.7 | 68.8 | 75.6 | 1.8× | 51.3 | 3.0 |

#### Change counts (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 53.4 | 49.3 | 56.2 | — | 84.8 | 3.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 33.8 | 32.5 | 34.2 | 0.6× | 33.5 | 3.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 78.5 | 70.3 | 79.7 | 1.5× | 55.8 | 3.0 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 36.8 | 35.9 | 37.4 | — | 42.4 | 4.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 36.3 | 35.5 | 37.0 | 1.0× | 37.9 | 4.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 26.1 | 25.4 | 26.3 | 0.7× | 22.3 | 4.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 94.9 | 90.6 | 103 | — | 64.7 | 4.0 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 38.4 | 36.9 | 39.6 | — | 44.6 | 5.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 89.6 | 87.1 | 92.2 | — | 44.6 | 5.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 94.6 | 91.7 | 103 | — | 71.4 | 5.6 |
| rtk summary | 7 | 123 | 130 | — | 57% | 125 | 118 | 127 | — | 103 | 5.6 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 24.3 | 23.4 | 25.8 | — | 20.1 | 5.6 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 84.4 | 83.5 | 95.7 | — | 259 | 2.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 80.0 | 77.8 | 86.8 | — | 254 | 2.5 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 176 | 164 | 190 | — | 377 | 3.4 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,186 | 1,149 | 1,205 | — | 1,060 | 8.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,057 | 1,033 | 1,084 | — | 991 | 6.7 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 99.9 | 97.0 | 107 | 1.2× | 324 | 2.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 12.9 | 12.6 | 13.1 | — | 11.2 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.3 | 12.0 | 12.5 | — | 6.7 | 2.4 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 44.7 | 38.8 | 45.7 | — | 17.9 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 43.2 | 40.1 | 46.6 | — | 29.0 | 3.4 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 39.7 | 37.2 | 44.0 | — | 17.9 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 9.3 | 8.7 | 9.7 | — | 13.4 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 47.0 | 36.9 | 49.2 | — | 20.1 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 40.7 | 37.2 | 42.2 | — | 17.9 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 57.8 | 57.0 | 58.4 | — | 75.9 | 13.1 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 58.3 | 57.0 | 61.2 | 1.0× | 80.4 | 13.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 48.4 | 47.6 | 48.9 | 0.8× | 87.1 | 13.1 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 95.1 | 87.6 | 110 | 1.6× | 98.2 | 13.1 |

#### Change counts (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 91.7 | 86.2 | 97.3 | — | 203 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 67.4 | 65.3 | 67.9 | 0.7× | 105 | 13.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 110 | 108 | 118 | 1.2× | 123 | 13.1 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 39.3 | 38.0 | 40.0 | — | 51.3 | 6.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 38.5 | 37.9 | 38.9 | 1.0× | 35.7 | 6.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.3 | 27.8 | 28.8 | 0.7× | 33.5 | 6.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 99.1 | 95.2 | 102 | — | 82.6 | 6.5 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 47.0 | 46.4 | 48.0 | — | 46.9 | 5.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 98.9 | 94.8 | 101 | — | 60.3 | 5.6 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 118 | 115 | 123 | — | 84.8 | 5.6 |
| rtk summary | 7 | 133 | 140 | — | 57% | 628 | 604 | 653 | — | 609 | 5.6 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 28.8 | 28.5 | 29.3 | — | 22.3 | 5.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 134 | 142 | — | 100% | 657 | 649 | 657 | — | 650 | 26.8 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 717 | 694 | 727 | — | 650 | 26.9 |
| raw pytest | 4 | 434 | 438 | — | 100% | 637 | 631 | 639 | — | 631 | 26.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 136 | 142 | — | 100% | 126 | 122 | 131 | — | 175 | 3.2 |
| rtk cargo test | 4 | 217 | 221 | — | 100% | 199 | 191 | 200 | — | 216 | 4.3 |
| raw cargo test | 2 | 3,014 | 3,016 | — | 100% | 114 | 113 | 115 | — | 156 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 194 | 192 | 194 | — | 228 | 112.5 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 179 | 178 | 179 | — | 200 | 113.4 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,480 | 1,471 | 1,482 | — | 3,341 | 129.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,527 | 1,500 | 1,529 | — | 3,547 | 129.9 |
| raw tsc | 5 | 80 | 85 | — | 100% | 1,460 | 1,457 | 1,461 | — | 3,397 | 130.1 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 397 | 391 | 399 | — | 469 | 79.6 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 447 | 439 | 449 | — | 462 | 79.7 |
| raw eslint | 2 | 172 | 174 | — | 100% | 382 | 378 | 384 | — | 456 | 79.7 |

#### Vitest: 30 test files, 3 failing

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 758 | 765 | — | 100% | 2,989 | 2,985 | 2,998 | — | 8,438 | 128.3 |
| rtk vitest ¹ | 5 | 52 | 57 | — | 0% | 3,042 | 3,036 | 3,046 | — | 8,428 | 128.1 |
| raw vitest | 3 | 1,462 | 1,465 | — | 100% | 3,003 | 2,972 | 3,008 | — | 8,462 | 128.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 174 | 180 | — | 100% | 1,960 | 1,891 | 1,975 | — | 4,456 | 112.6 |
| rtk npm test | 4 | 735 | 739 | — | 100% | 1,970 | 1,929 | 2,026 | — | 4,462 | 115.6 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 2,010 | 1,981 | 2,024 | — | 4,422 | 115.6 |
| rtk jest | 3 | 1,666 | 1,669 | — | 100% | 1,669 | 1,610 | 1,688 | — | 4,094 | 114.9 |
| raw npm test | 2 | 747 | 749 | — | 100% | 1,910 | 1,864 | 1,919 | — | 4,400 | 112.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 145 | 187 | — | 4/4 PNGs | 1,667 | 1,653 | 1,675 | — | 2,472 | 39.7 |
| agent-browser (12 calls) ¹ | 113 | 192 | 305 | — | 4/4 PNGs | 2,258 | 2,212 | 2,338 | — | 3,681 | 51.7 |
| agent-browser batch (1 call) | 119 | 192 | 311 | — | 4/4 PNGs | 2,183 | 2,126 | 2,234 | — | 3,394 | 51.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,482 | 1,335 | 1,730 | — | 1,981 | 38.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,913 | 1,581 | 2,002 | — | 2,294 | 38.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,192 | 1,946 | 2,310 | — | 3,428 | 54.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 2,048 | 2,022 | 2,458 | — | 3,228 | 52.1 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 122 | 121 | 126 | — | 31.2 | 2.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 142 | 169 | — | 100% | 1,566 | 1,375 | 2,442 | — | 2,256 | 39.1 |
| agent-browser (4 calls) | 32 | 161 | 193 | — | 100% | 2,599 | 1,854 | 3,706 | — | 3,569 | 52.6 |
| agent-browser batch (1 call) | 34 | 162 | 196 | — | 100% | 2,086 | 2,062 | 2,936 | — | 3,441 | 52.4 |

#### Accessibility tree of the whole page

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,367 | 1,345 | 1,368 | — | 2,175 | 38.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 2,121 | 2,070 | 2,130 | — | 3,453 | 51.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 2,085 | 1,978 | 2,121 | — | 3,394 | 52.8 |

#### Accessibility tree of one form

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,451 | 1,316 | 1,541 | — | 2,175 | 38.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 2,106 | 2,074 | 2,115 | — | 3,497 | 53.1 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 2,099 | 2,052 | 2,229 | — | 3,269 | 52.5 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 16.4 | 16.5 |
| console | 14.9 | 17.1 |
| screenshot #card | 47.9 | 56.4 |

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
