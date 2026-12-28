# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 2025Server; machine: AMD64; logical CPUs: 4; bykit: bykit 0.4.38; commit: 82f0759; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.2; python: 3.12.10; node: v22.24.0; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 11.4 | 10.3 | 12.8 | — | 11.2 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 11.5 | 10.3 | 11.7 | — | 17.9 | 1.7 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 37.5 | 34.6 | 38.1 | 3.3× | 26.8 | 2.8 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 143 | 138 | 160 | — | 73.7 | 6.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 78.9 | 77.1 | 82.9 | 6.9× | 73.7 | 6.4 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 10.7 | 10.3 | 12.8 | 0.9× | 8.9 | 1.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 7.7 | 7.0 | 8.4 | — | 6.7 | 1.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.3 | 6.8 | 7.4 | — | 2.2 | 1.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 29.6 | 27.4 | 32.8 | — | 15.6 | 2.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 29.2 | 27.6 | 35.7 | — | 15.6 | 2.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 27.7 | 26.3 | 31.4 | — | 11.2 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.8 | 5.5 | 5.9 | — | 2.2 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 27.4 | 25.7 | 27.9 | — | 17.9 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 28.1 | 26.3 | 28.9 | — | 11.2 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 25.1 | 24.5 | 25.9 | — | 24.6 | 3.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 25.0 | 23.9 | 25.9 | 1.0× | 24.6 | 3.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 18.4 | 17.9 | 19.2 | 0.7× | 15.6 | 3.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 48.2 | 46.5 | 51.2 | 1.9× | 29.0 | 3.0 |

#### Change counts (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 31.5 | 29.5 | 36.0 | — | 58.0 | 3.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 20.7 | 19.4 | 21.6 | 0.7× | 20.1 | 3.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 49.8 | 47.8 | 53.0 | 1.6× | 29.0 | 3.0 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 23.9 | 22.0 | 24.2 | — | 22.3 | 4.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 22.9 | 22.1 | 23.3 | 1.0× | 26.8 | 4.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 16.5 | 15.8 | 16.8 | 0.7× | 13.4 | 4.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 63.4 | 61.7 | 64.0 | — | 42.4 | 4.0 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 146 | 154 | — | 100% | 25.5 | 23.6 | 26.9 | — | 24.6 | 5.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 64.7 | 60.7 | 65.9 | — | 37.9 | 5.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 66.2 | 64.9 | 71.9 | — | 26.8 | 5.6 |
| rtk summary | 7 | 123 | 130 | — | 57% | 85.1 | 81.4 | 90.8 | — | 69.2 | 5.6 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 16.5 | 15.4 | 17.2 | — | 15.6 | 5.6 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 43.6 | 40.3 | 46.1 | — | 103 | 2.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 38.4 | 37.6 | 40.3 | — | 129 | 2.5 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 99.8 | 96.0 | 106 | — | 154 | 3.4 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 548 | 528 | 570 | — | 462 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 478 | 462 | 500 | — | 442 | 6.7 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 43.6 | 42.9 | 50.3 | 1.1× | 136 | 2.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 8.5 | 8.0 | 9.5 | — | 4.5 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 8.3 | 7.6 | 8.5 | — | 8.9 | 2.4 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 30.0 | 28.4 | 32.4 | — | 24.6 | 3.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 30.5 | 28.6 | 34.3 | — | 11.2 | 3.4 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 29.9 | 27.1 | 32.9 | — | 17.9 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 6.3 | 5.8 | 7.0 | — | 13.4 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 30.1 | 29.0 | 33.8 | — | 11.2 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 29.7 | 27.4 | 30.6 | — | 13.4 | 2.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 36.5 | 35.1 | 36.6 | — | 46.9 | 13.1 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 35.9 | 35.2 | 36.1 | 1.0× | 49.1 | 13.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 28.9 | 28.3 | 29.9 | 0.8× | 49.1 | 13.1 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 61.6 | 58.2 | 63.7 | 1.7× | 58.0 | 13.1 |

#### Change counts (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 50.7 | 48.1 | 55.9 | — | 100 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 36.4 | 34.3 | 38.2 | 0.7× | 62.5 | 13.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 67.2 | 64.0 | 73.7 | 1.3× | 64.7 | 13.1 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 26.2 | 24.1 | 26.9 | — | 26.8 | 6.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 25.2 | 23.9 | 25.7 | 1.0× | 35.7 | 6.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 19.2 | 17.7 | 19.9 | 0.7× | 20.1 | 6.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 67.5 | 63.4 | 71.7 | — | 53.6 | 6.4 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 157 | 165 | — | 100% | 29.1 | 28.7 | 31.3 | — | 42.4 | 5.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 71.9 | 63.9 | 78.1 | — | 29.0 | 5.6 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 78.0 | 73.9 | 81.4 | — | 53.6 | 5.6 |
| rtk summary | 7 | 133 | 140 | — | 57% | 390 | 375 | 446 | — | 386 | 5.6 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 18.7 | 17.7 | 20.0 | — | 15.6 | 5.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 136 | 144 | — | 100% | 341 | 337 | 341 | — | 344 | 26.7 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 373 | 357 | 382 | — | 356 | 26.7 |
| raw pytest | 4 | 434 | 438 | — | 100% | 328 | 322 | 329 | — | 322 | 26.9 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 139 | 145 | — | 100% | 70.0 | 66.3 | 70.8 | — | 78.1 | 3.2 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 119 | 116 | 126 | — | 103 | 4.3 |
| raw cargo test | 2 | 3,014 | 3,016 | — | 100% | 64.1 | 63.5 | 64.3 | — | 78.1 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 126 | 123 | 126 | — | 134 | 112.5 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 117 | 111 | 119 | — | 109 | 113.0 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 883 | 851 | 885 | — | 2,262 | 130.1 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 894 | 883 | 903 | — | 2,138 | 130.0 |
| raw tsc | 5 | 80 | 85 | — | 100% | 861 | 844 | 862 | — | 2,150 | 131.1 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 240 | 231 | 243 | — | 312 | 79.4 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 276 | 272 | 280 | — | 316 | 80.0 |
| raw eslint | 2 | 172 | 174 | — | 100% | 226 | 225 | 229 | — | 297 | 80.0 |

#### Vitest: 30 test files, 3 failing

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 759 | 766 | — | 100% | 1,705 | 1,666 | 1,725 | — | 4,775 | 128.2 |
| rtk vitest ¹ | 5 | 52 | 57 | — | 0% | 1,738 | 1,680 | 1,740 | — | 4,734 | 128.0 |
| raw vitest | 3 | 1,462 | 1,465 | — | 100% | 1,706 | 1,660 | 1,709 | — | 4,809 | 128.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 178 | 184 | — | 100% | 1,196 | 1,166 | 1,224 | — | 2,656 | 116.0 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,195 | 1,161 | 1,200 | — | 2,644 | 115.1 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 1,231 | 1,195 | 1,249 | — | 2,709 | 114.8 |
| rtk jest | 3 | 1,663 | 1,666 | — | 100% | 1,009 | 982 | 1,023 | — | 2,462 | 116.0 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,155 | 1,135 | 1,181 | — | 2,534 | 116.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 145 | 187 | — | 4/4 PNGs | 1,369 | 1,324 | 1,407 | — | 1,291 | 40.0 |
| agent-browser (12 calls) ¹ | 113 | 192 | 305 | — | 4/4 PNGs | 1,949 | 1,890 | 2,008 | — | 2,328 | 52.5 |
| agent-browser batch (1 call) | 119 | 192 | 311 | — | 4/4 PNGs | 1,994 | 1,863 | 2,441 | — | 2,181 | 54.6 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,232 | 966 | 1,237 | — | 1,144 | 38.1 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,459 | 1,259 | 1,486 | — | 1,344 | 37.9 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,765 | 1,603 | 1,790 | — | 2,125 | 52.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,716 | 1,693 | 1,724 | — | 2,003 | 52.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 116 | 115 | 117 | — | 15.6 | 2.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,098 | 977 | 1,113 | — | 1,144 | 39.7 |
| agent-browser (4 calls) | 32 | 160 | 192 | — | 100% | 1,735 | 1,690 | 1,740 | — | 2,184 | 52.4 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 1,825 | 1,497 | 1,897 | — | 2,112 | 52.3 |

#### Accessibility tree of the whole page

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,197 | 1,059 | 1,289 | — | 1,231 | 39.1 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,704 | 1,654 | 1,746 | — | 2,175 | 54.4 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,723 | 1,648 | 2,849 | — | 2,166 | 52.1 |

#### Accessibility tree of one form

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,102 | 977 | 1,157 | — | 1,056 | 38.3 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,706 | 1,684 | 1,751 | — | 2,100 | 52.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,677 | 1,627 | 1,722 | — | 1,991 | 52.5 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 10.4 | 10.1 |
| console | 9.7 | 11.0 |
| screenshot #card | 44.3 | 43.8 |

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
