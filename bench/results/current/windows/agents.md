# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 2025Server; machine: AMD64; logical CPUs: 4; bykit: bykit 0.4.37; commit: 6d697ff; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.2; python: 3.12.10; node: v22.24.0; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 16.0 | 15.1 | 17.0 | — | 17.9 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 15.3 | 14.9 | 17.8 | — | 24.6 | 1.6 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 46.9 | 45.5 | 49.8 | 3.1× | 37.9 | 2.8 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 170 | 162 | 176 | — | 109 | 6.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 106 | 98.9 | 109 | 6.9× | 93.8 | 6.4 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 14.8 | 14.4 | 16.8 | 1.0× | 22.3 | 1.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 11.1 | 10.7 | 11.3 | — | 17.9 | 1.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.7 | 10.7 | 11.1 | — | 13.4 | 1.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 35.3 | 32.4 | 37.1 | — | 15.6 | 2.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 36.4 | 32.9 | 37.6 | — | 17.9 | 2.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 32.7 | 31.7 | 34.7 | — | 20.1 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 8.8 | 8.6 | 9.3 | — | 4.5 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 35.3 | 31.8 | 36.5 | — | 20.1 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 34.0 | 31.2 | 35.9 | — | 15.6 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 38.2 | 37.9 | 38.5 | — | 35.7 | 3.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 38.7 | 37.3 | 41.4 | 1.0× | 42.4 | 3.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 28.9 | 28.2 | 29.1 | 0.8× | 24.6 | 3.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 66.2 | 62.2 | 68.9 | 1.7× | 44.6 | 3.0 |

#### Change counts (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 49.8 | 48.2 | 50.9 | — | 78.1 | 3.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 30.2 | 29.8 | 31.1 | 0.6× | 35.7 | 3.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 64.1 | 62.5 | 67.2 | 1.3× | 53.6 | 3.0 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 36.9 | 35.2 | 39.0 | — | 31.2 | 4.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 36.2 | 35.2 | 36.6 | 1.0× | 33.5 | 4.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 25.8 | 25.0 | 26.0 | 0.7× | 26.8 | 4.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 87.4 | 84.5 | 89.4 | — | 71.4 | 4.0 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 37.8 | 36.7 | 38.7 | — | 26.8 | 5.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 78.9 | 76.9 | 85.8 | — | 55.8 | 5.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 84.1 | 79.8 | 87.0 | — | 60.3 | 5.6 |
| rtk summary | 7 | 123 | 130 | — | 57% | 133 | 123 | 139 | — | 112 | 5.6 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 24.0 | 23.6 | 24.6 | — | 22.3 | 5.6 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 66.3 | 63.7 | 66.9 | — | 196 | 2.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 63.0 | 59.1 | 76.4 | — | 190 | 2.5 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 133 | 126 | 141 | — | 252 | 3.4 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 741 | 721 | 765 | — | 685 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 653 | 615 | 692 | — | 589 | 6.7 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 72.5 | 67.1 | 80.8 | 1.2× | 230 | 2.4 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 13.0 | 12.8 | 13.2 | — | 4.5 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.6 | 12.1 | 12.9 | — | 17.9 | 2.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 37.5 | 34.5 | 41.5 | — | 24.6 | 3.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 39.5 | 36.6 | 41.7 | — | 29.0 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 38.4 | 32.6 | 44.0 | — | 29.0 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 9.0 | 8.5 | 9.4 | — | 4.5 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 34.9 | 32.9 | 36.9 | — | 20.1 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 36.2 | 32.9 | 38.9 | — | 17.9 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 51.2 | 50.8 | 51.5 | — | 73.7 | 13.1 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 51.1 | 50.0 | 51.2 | 1.0× | 73.7 | 13.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 41.4 | 40.7 | 43.3 | 0.8× | 58.0 | 13.1 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 81.0 | 76.2 | 90.0 | 1.6× | 87.1 | 13.1 |

#### Change counts (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 78.4 | 72.8 | 79.2 | — | 154 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 52.2 | 50.1 | 54.4 | 0.7× | 67.0 | 13.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 86.3 | 82.6 | 87.6 | 1.1× | 105 | 13.1 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 39.6 | 39.2 | 41.5 | — | 49.1 | 6.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 39.2 | 38.2 | 40.0 | 1.0× | 46.9 | 6.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 28.8 | 28.0 | 29.1 | 0.7× | 22.3 | 6.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 94.0 | 89.7 | 99.2 | — | 82.6 | 6.4 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 46.5 | 46.1 | 48.4 | — | 46.9 | 5.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 86.5 | 81.4 | 93.1 | — | 64.7 | 5.6 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 101 | 94.7 | 105 | — | 105 | 5.6 |
| rtk summary | 7 | 133 | 140 | — | 57% | 705 | 624 | 716 | — | 665 | 5.6 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 28.9 | 28.1 | 29.7 | — | 24.6 | 5.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 136 | 144 | — | 100% | 582 | 560 | 591 | — | 578 | 26.8 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 609 | 600 | 614 | — | 575 | 26.8 |
| raw pytest | 4 | 433 | 437 | — | 100% | 563 | 538 | 565 | — | 550 | 26.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 138 | 144 | — | 100% | 107 | 106 | 109 | — | 112 | 3.2 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 172 | 162 | 172 | — | 134 | 4.2 |
| raw cargo test | 2 | 3,014 | 3,016 | — | 100% | 102 | 97.3 | 102 | — | 116 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 196 | 192 | 198 | — | 234 | 114.3 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 186 | 181 | 187 | — | 212 | 112.4 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,342 | 1,318 | 1,357 | — | 3,334 | 130.2 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,388 | 1,368 | 1,407 | — | 3,372 | 130.3 |
| raw tsc | 5 | 80 | 85 | — | 100% | 1,349 | 1,328 | 1,352 | — | 3,447 | 129.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 371 | 362 | 372 | — | 456 | 79.8 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 406 | 400 | 411 | — | 466 | 80.0 |
| raw eslint | 2 | 169 | 171 | — | 100% | 353 | 345 | 353 | — | 394 | 79.6 |

#### Vitest: 30 test files, 3 failing

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 753 | 760 | — | 100% | 2,743 | 2,718 | 2,754 | — | 7,666 | 128.4 |
| rtk vitest ¹ | 5 | 51 | 56 | — | 0% | 2,756 | 2,750 | 2,763 | — | 7,719 | 128.2 |
| raw vitest | 3 | 1,458 | 1,461 | — | 100% | 2,714 | 2,705 | 2,722 | — | 7,759 | 128.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 175 | 181 | — | 100% | 1,806 | 1,781 | 1,810 | — | 4,078 | 113.9 |
| rtk npm test | 4 | 735 | 739 | — | 100% | 1,800 | 1,773 | 1,845 | — | 4,075 | 115.1 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 1,836 | 1,790 | 1,848 | — | 4,041 | 114.9 |
| rtk jest | 3 | 1,661 | 1,664 | — | 100% | 1,488 | 1,446 | 1,511 | — | 3,669 | 115.9 |
| raw npm test | 2 | 747 | 749 | — | 100% | 1,735 | 1,722 | 1,745 | — | 4,016 | 112.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 144 | 186 | — | 4/4 PNGs | 1,454 | 1,425 | 1,462 | — | 2,294 | 40.2 |
| agent-browser (12 calls) ¹ | 113 | 188 | 301 | — | 4/4 PNGs | 2,141 | 1,977 | 2,176 | — | 3,469 | 51.9 |
| agent-browser batch (1 call) | 119 | 188 | 307 | — | 4/4 PNGs | 2,083 | 2,014 | 2,105 | — | 3,334 | 52.4 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,271 | 1,197 | 1,341 | — | 2,056 | 37.6 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,668 | 1,577 | 1,708 | — | 2,222 | 37.0 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,972 | 1,868 | 2,113 | — | 3,388 | 52.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,931 | 1,802 | 1,970 | — | 3,197 | 52.1 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 125 | 122 | 127 | — | 34.4 | 2.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 142 | 169 | — | 100% | 1,537 | 1,241 | 2,017 | — | 2,197 | 38.4 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 3,087 | 2,020 | 3,421 | — | 3,494 | 52.4 |
| agent-browser batch (1 call) | 34 | 161 | 195 | — | 100% | 3,143 | 2,034 | 4,275 | — | 3,391 | 52.3 |

#### Accessibility tree of the whole page

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,357 | 1,146 | 1,376 | — | 1,966 | 38.1 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,974 | 1,809 | 1,977 | — | 3,338 | 52.7 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,943 | 1,905 | 1,988 | — | 3,347 | 52.3 |

#### Accessibility tree of one form

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,317 | 1,292 | 1,423 | — | 2,062 | 38.7 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,928 | 1,834 | 1,982 | — | 3,328 | 51.8 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,950 | 1,870 | 1,961 | — | 3,138 | 52.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 17.7 | 17.0 |
| console | 16.5 | 18.8 |
| screenshot #card | 47.8 | 55.1 |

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
