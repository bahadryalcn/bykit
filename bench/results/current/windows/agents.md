# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 2025Server; machine: AMD64; logical CPUs: 4; bykit: bykit 0.4.40; commit: e5552e8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.2; python: 3.12.10; node: v22.24.0; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 18.8 | 17.7 | 19.2 | — | 26.8 | 1.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 20.1 | 18.1 | 21.9 | — | 24.6 | 1.8 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 60.3 | 56.3 | 62.9 | 3.0× | 51.3 | 2.7 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 261 | 234 | 272 | — | 143 | 6.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 151 | 144 | 161 | 7.5× | 132 | 6.4 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 18.7 | 16.9 | 20.3 | 0.9× | 15.6 | 1.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 13.1 | 12.6 | 13.2 | — | 11.2 | 1.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 12.5 | 12.4 | 12.8 | — | 8.9 | 1.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 46.8 | 41.9 | 53.9 | — | 22.3 | 2.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 48.0 | 42.0 | 51.8 | — | 22.3 | 2.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 45.6 | 40.6 | 47.3 | — | 24.6 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 10.8 | 10.3 | 11.2 | — | 13.4 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 41.4 | 39.2 | 43.8 | — | 31.2 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 45.7 | 40.6 | 48.8 | — | 20.1 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 45.5 | 44.1 | 45.7 | — | 42.4 | 3.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 45.2 | 44.2 | 45.3 | 1.0× | 42.4 | 3.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 33.7 | 33.0 | 34.3 | 0.7× | 35.7 | 3.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 79.6 | 74.3 | 85.0 | 1.7× | 55.8 | 3.0 |

#### Change counts (8 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 57.1 | 53.7 | 58.7 | — | 91.5 | 3.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 36.8 | 36.0 | 38.2 | 0.6× | 35.7 | 3.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 80.5 | 78.5 | 81.0 | 1.4× | 64.7 | 3.0 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 41.9 | 41.3 | 42.7 | — | 29.0 | 4.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 41.6 | 41.0 | 41.9 | 1.0× | 37.9 | 4.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 29.6 | 29.1 | 29.9 | 0.7× | 24.6 | 4.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 110 | 103 | 115 | — | 89.3 | 4.0 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 128 | 136 | — | 100% | 43.9 | 42.6 | 46.5 | — | 31.2 | 5.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 99.9 | 92.1 | 105 | — | 58.0 | 5.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 105 | 94.4 | 115 | — | 62.5 | 5.6 |
| rtk summary | 7 | 123 | 130 | — | 57% | 129 | 125 | 137 | — | 118 | 5.6 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 27.1 | 26.1 | 29.5 | — | 20.1 | 5.6 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 86.3 | 85.1 | 130 | — | 279 | 2.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 80.4 | 78.7 | 86.8 | — | 257 | 2.5 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 195 | 171 | 213 | — | 400 | 3.4 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,246 | 1,241 | 1,287 | — | 1,107 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,129 | 1,080 | 1,152 | — | 1,062 | 6.7 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 105 | 100 | 115 | 1.3× | 337 | 2.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 13.9 | 13.7 | 14.3 | — | 11.2 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 13.6 | 13.2 | 14.3 | — | 13.4 | 2.4 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 50.1 | 39.7 | 59.3 | — | 24.6 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 45.9 | 40.5 | 54.4 | — | 29.0 | 3.6 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 48.5 | 39.9 | 50.6 | — | 22.3 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 10.0 | 9.6 | 10.3 | — | 8.9 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 42.7 | 38.0 | 47.0 | — | 20.1 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 46.5 | 38.6 | 51.3 | — | 15.6 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 61.0 | 59.8 | 61.5 | — | 93.8 | 13.1 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 61.4 | 60.5 | 62.4 | 1.0× | 87.1 | 13.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 49.9 | 48.2 | 50.5 | 0.8× | 91.5 | 13.1 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 95.0 | 91.0 | 99.7 | 1.6× | 109 | 13.1 |

#### Change counts (60 files)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 95.4 | 84.5 | 96.6 | — | 190 | 13.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 70.4 | 68.5 | 70.8 | 0.7× | 109 | 13.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 113 | 108 | 116 | 1.2× | 143 | 13.1 |

#### Unified patch (one changed file)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 42.5 | 41.5 | 42.5 | — | 46.9 | 6.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 43.6 | 41.3 | 43.8 | 1.0× | 37.9 | 6.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 30.7 | 30.1 | 31.1 | 0.7× | 33.5 | 6.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 104 | 101 | 118 | — | 82.6 | 6.5 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 138 | 146 | — | 100% | 52.6 | 51.4 | 53.2 | — | 42.4 | 5.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 133 | 103 | 155 | — | 107 | 5.6 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 129 | 125 | 140 | — | 105 | 5.6 |
| rtk summary | 7 | 133 | 140 | — | 57% | 656 | 619 | 704 | — | 625 | 5.6 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 31.6 | 30.6 | 32.2 | — | 29.0 | 5.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 118 | 126 | — | 100% | 695 | 695 | 706 | — | 694 | 26.9 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 756 | 744 | 765 | — | 725 | 27.0 |
| raw pytest | 4 | 434 | 438 | — | 100% | 689 | 674 | 694 | — | 666 | 26.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 121 | 127 | — | 100% | 139 | 136 | 139 | — | 147 | 3.2 |
| rtk cargo test | 4 | 217 | 221 | — | 100% | 213 | 203 | 221 | — | 197 | 4.3 |
| raw cargo test | 2 | 3,014 | 3,016 | — | 100% | 122 | 120 | 123 | — | 131 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 218 | 213 | 222 | — | 262 | 112.5 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 208 | 199 | 216 | — | 244 | 111.4 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,583 | 1,558 | 1,592 | — | 3,697 | 128.2 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,626 | 1,595 | 1,644 | — | 3,591 | 127.4 |
| raw tsc | 5 | 80 | 85 | — | 100% | 1,569 | 1,543 | 1,576 | — | 3,722 | 127.9 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 428 | 425 | 433 | — | 506 | 77.8 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 488 | 473 | 490 | — | 531 | 77.3 |
| raw eslint | 2 | 172 | 174 | — | 100% | 414 | 407 | 416 | — | 503 | 77.7 |

#### Vitest: 30 test files, 3 failing

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 741 | 748 | — | 100% | 3,222 | 3,211 | 3,232 | — | 9,069 | 126.4 |
| rtk vitest ¹ | 5 | 52 | 57 | — | 0% | 3,228 | 3,208 | 3,248 | — | 9,031 | 126.2 |
| raw vitest | 3 | 1,462 | 1,465 | — | 100% | 3,184 | 3,180 | 3,215 | — | 8,988 | 126.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 159 | 165 | — | 100% | 2,097 | 2,052 | 2,105 | — | 4,800 | 114.1 |
| rtk npm test | 4 | 735 | 739 | — | 100% | 2,137 | 2,077 | 2,149 | — | 4,725 | 112.4 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 2,168 | 2,106 | 2,170 | — | 4,738 | 112.8 |
| rtk jest | 3 | 1,662 | 1,665 | — | 100% | 1,766 | 1,738 | 1,768 | — | 4,262 | 112.9 |
| raw npm test | 2 | 747 | 749 | — | 100% | 2,063 | 2,047 | 2,065 | — | 4,747 | 113.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 145 | 187 | — | 4/4 PNGs | 1,754 | 1,689 | 1,761 | — | 2,559 | 39.6 |
| agent-browser (12 calls) ¹ | 113 | 192 | 305 | — | 4/4 PNGs | 2,274 | 2,233 | 2,398 | — | 4,012 | 52.1 |
| agent-browser batch (1 call) | 119 | 192 | 311 | — | 4/4 PNGs | 2,166 | 2,080 | 2,185 | — | 3,809 | 53.6 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,458 | 1,305 | 1,541 | — | 2,306 | 38.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,812 | 1,681 | 1,814 | — | 2,519 | 38.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,141 | 2,023 | 2,142 | — | 3,694 | 51.9 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 2,032 | 1,826 | 2,044 | — | 3,572 | 52.1 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 124 | 123 | 124 | — | 34.4 | 2.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 142 | 169 | — | 100% | 1,452 | 1,333 | 4,084 | — | 2,447 | 39.0 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 2,200 | 1,956 | 2,736 | — | 3,719 | 52.2 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 2,197 | 2,046 | 2,360 | — | 3,631 | 54.7 |

#### Accessibility tree of the whole page

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,363 | 1,319 | 1,502 | — | 2,294 | 38.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 2,118 | 2,023 | 2,195 | — | 3,672 | 52.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 2,058 | 1,937 | 2,058 | — | 3,656 | 54.4 |

#### Accessibility tree of one form

**Windows x64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,495 | 1,395 | 1,507 | — | 2,341 | 38.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 2,078 | 1,995 | 2,099 | — | 3,866 | 52.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 2,135 | 2,070 | 2,228 | — | 3,612 | 51.7 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 18.2 | 18.3 |
| console | 17.3 | 19.7 |
| screenshot #card | 49.4 | 55.6 |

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
