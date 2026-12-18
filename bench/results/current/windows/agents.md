# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.32; commit: a22a32a + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 13.8 | 11.5 | 16.1 | — | 6.7 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 13.2 | 12.2 | 14.0 | — | 8.9 | 1.9 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 32.7 | 30.9 | 34.2 | 2.5× | 29.0 | 3.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 102 | 95.5 | 104 | — | 91.5 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 82.0 | 80.1 | 85.2 | 6.2× | 73.7 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 15.0 | 14.1 | 15.5 | 1.1× | 11.2 | 3.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 8.8 | 8.1 | 9.3 | — | 2.2 | 1.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 8.3 | 7.6 | 9.2 | — | 6.7 | 1.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 18.1 | 17.2 | 19.1 | — | 17.9 | 2.7 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 17.2 | 16.9 | 18.2 | — | 8.9 | 2.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 16.9 | 15.9 | 17.9 | — | 11.2 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 7.0 | 6.9 | 8.2 | — | 8.9 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 17.5 | 16.0 | 18.6 | — | 15.6 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 16.9 | 15.6 | 17.8 | — | 13.4 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 34.5 | 34.0 | 36.3 | — | 29.0 | 2.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 35.7 | 35.0 | 38.7 | 1.0× | 26.8 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 33.7 | 32.5 | 36.0 | 1.0× | 33.5 | 2.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 56.0 | 54.1 | 61.1 | 1.6× | 60.3 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 43.5 | 41.4 | 43.8 | — | 71.4 | 2.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 38.5 | 36.7 | 42.7 | 0.9× | 31.2 | 2.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 61.4 | 56.9 | 65.3 | 1.4× | 73.7 | 2.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 30.8 | 29.5 | 31.7 | — | 29.0 | 3.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 30.7 | 28.6 | 31.9 | 1.0× | 31.2 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 31.4 | 28.3 | 34.1 | 1.0× | 24.6 | 3.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 87.0 | 84.5 | 87.4 | — | 80.4 | 3.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 34.8 | 32.6 | 36.1 | — | 33.5 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 45.1 | 42.2 | 45.9 | — | 58.0 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 44.9 | 43.7 | 46.5 | — | 37.9 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 71.8 | 54.7 | 77.6 | — | 73.7 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 23.3 | 21.6 | 23.8 | — | 20.1 | 5.9 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 39.4 | 37.0 | 41.8 | — | 201 | 3.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 35.8 | 33.3 | 37.7 | — | 174 | 3.6 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 61.9 | 58.5 | 64.1 | — | 221 | 4.0 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 788 | 739 | 797 | — | 779 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 714 | 689 | 783 | — | 714 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 40.0 | 38.0 | 44.0 | 1.1× | 214 | 3.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 9.4 | 8.9 | 10.2 | — | 4.5 | 2.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 8.8 | 8.3 | 8.9 | — | 4.5 | 2.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 18.6 | 17.5 | 19.0 | — | 15.6 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 18.0 | 17.5 | 20.6 | — | 17.9 | 3.6 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 18.1 | 16.4 | 18.7 | — | 11.2 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 7.1 | 6.6 | 7.8 | — | 2.2 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 16.4 | 15.8 | 16.7 | — | 13.4 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 16.4 | 15.7 | 17.1 | — | 17.9 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 42.1 | 40.5 | 44.0 | — | 49.1 | 12.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 41.7 | 40.4 | 43.8 | 1.0× | 53.6 | 12.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 41.1 | 38.7 | 46.8 | 1.0× | 91.5 | 12.6 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 63.5 | 61.6 | 65.0 | 1.5× | 89.3 | 12.6 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 58.4 | 56.8 | 62.5 | — | 129 | 12.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 52.1 | 49.3 | 52.9 | 0.9× | 51.3 | 12.6 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 77.7 | 72.4 | 79.1 | 1.3× | 109 | 12.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 33.8 | 30.6 | 35.5 | — | 26.8 | 5.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 32.7 | 31.6 | 34.8 | 1.0× | 31.2 | 5.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 31.8 | 30.6 | 32.4 | 0.9× | 29.0 | 5.8 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 92.2 | 84.2 | 264 | — | 125 | 5.9 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 58.0 | 54.9 | 67.4 | — | 53.6 | 5.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 61.2 | 55.3 | 63.4 | — | 71.4 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 59.2 | 57.8 | 64.4 | — | 82.6 | 5.8 |
| rtk summary | 7 | 131 | 138 | — | 57% | 355 | 343 | 497 | — | 368 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 35.8 | 32.4 | 81.3 | — | 31.2 | 5.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 132 | 140 | — | 100% | 648 | 632 | 651 | — | 622 | 40.4 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 649 | 643 | 678 | — | 662 | 40.5 |
| raw pytest | 4 | 449 | 453 | — | 100% | 633 | 623 | 634 | — | 597 | 40.3 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 136 | 142 | — | 100% | 74.5 | 68.8 | 80.7 | — | 75.0 | 3.2 |
| rtk cargo test | 4 | 216 | 220 | — | 100% | 84.5 | 82.3 | 85.5 | — | 96.9 | 4.2 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 58.8 | 57.8 | 58.9 | — | 78.1 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 515 | 507 | 516 | — | 1,084 | 228.7 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 536 | 524 | 541 | — | 1,150 | 229.4 |
| raw tsc | 5 | 80 | 85 | — | 100% | 506 | 497 | 508 | — | 1,062 | 229.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 215 | 208 | 215 | — | 259 | 85.2 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 222 | 219 | 228 | — | 228 | 86.0 |
| raw eslint | 2 | 166 | 168 | — | 100% | 205 | 199 | 206 | — | 219 | 85.8 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 153 | 160 | — | 100% | 786 | 597 | 846 | — | 4,712 | 142.8 |
| rtk vitest ¹ | 5 | 52 | 57 | — | 0% | 651 | 614 | 784 | — | 4,731 | 141.6 |
| raw vitest | 3 | 1,076 | 1,079 | — | 100% | 783 | 602 | 787 | — | 4,634 | 142.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 173 | 179 | — | 100% | 1,449 | 1,427 | 1,475 | — | 15,825 | 118.5 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,274 | 1,253 | 1,519 | — | 15,928 | 118.4 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 1,509 | 1,258 | 1,518 | — | 15,991 | 118.2 |
| rtk jest | 3 | 2,013 | 2,016 | — | 100% | 1,041 | 1,016 | 1,181 | — | 15,475 | 118.1 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,271 | 1,211 | 1,412 | — | 15,753 | 118.3 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 143 | 185 | — | 4/4 PNGs | 686 | 681 | 689 | — | 1,772 | 116.8 |
| agent-browser (12 calls) ¹ | 113 | 184 | 297 | — | 4/4 PNGs | 995 | 915 | 1,088 | — | 2,675 | 129.0 |
| agent-browser batch (1 call) | 119 | 184 | 303 | — | 4/4 PNGs | 880 | 838 | 1,192 | — | 2,303 | 131.6 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 357 | 339 | 448 | — | 1,372 | 43.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 485 | 477 | 501 | — | 1,572 | 60.4 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 720 | 673 | 765 | — | 2,575 | 111.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 659 | 624 | 801 | — | 2,497 | 96.3 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 122 | 118 | 122 | — | 21.9 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 518 | 476 | 524 | — | 1,484 | 79.7 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 804 | 768 | 815 | — | 2,356 | 109.3 |
| agent-browser batch (1 call) | 34 | 154 | 188 | — | 100% | 755 | 735 | 768 | — | 2,194 | 106.5 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 545 | 503 | 550 | — | 1,500 | 78.3 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 909 | 741 | 965 | — | 2,384 | 107.7 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 802 | 755 | 988 | — | 2,153 | 107.3 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 580 | 500 | 631 | — | 1,634 | 102.1 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 786 | 765 | 800 | — | 2,359 | 110.9 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 752 | 738 | 758 | — | 2,150 | 96.7 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 13.0 | 13.7 |
| console | 12.8 | 14.6 |
| screenshot #card | 30.2 | 34.6 |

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
