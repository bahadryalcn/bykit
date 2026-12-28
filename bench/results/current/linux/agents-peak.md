# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.38; commit: 82f0759; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 5.5 | 5.2 | 5.7 | — | 4.8 | 9.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 5.6 | 5.0 | 20.8 | — | 4.6 | 9.3 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 15.4 | 13.4 | 16.5 | 2.8× | 11.8 | 12.5 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 29.2 | 26.9 | 36.7 | — | 16.1 | 15.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 14.7 | 13.6 | 18.6 | 2.6× | 12.2 | 11.4 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 6.8 | 6.7 | 7.7 | 1.2× | 6.5 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.8 | 4.4 | 6.3 | — | 3.9 | 8.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 4.2 | 4.0 | 4.4 | — | 3.6 | 8.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 9.0 | 7.2 | 20.0 | — | 6.1 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 23.8 | 7.7 | 29.9 | — | 6.2 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 7.8 | 6.8 | 8.2 | — | 5.5 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.7 | 3.5 | 26.6 | — | 2.8 | 7.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 8.3 | 6.7 | 15.7 | — | 5.7 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.8 | 7.7 | 7.9 | — | 5.4 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 7.1 | 6.9 | 7.7 | — | 6.6 | 6.8 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 6.3 | 6.1 | 7.1 | 0.9× | 6.0 | 7.5 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 4.7 | 4.5 | 4.7 | 0.7× | 4.1 | 5.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 11.0 | 10.7 | 11.1 | 1.6× | 9.2 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 7.2 | 6.5 | 7.3 | — | 8.2 | 7.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 4.7 | 4.6 | 5.5 | 0.6× | 4.4 | 5.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 11.5 | 11.5 | 12.5 | 1.6× | 10.0 | 9.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.2 | 5.1 | 18.5 | — | 4.7 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 5.1 | 4.6 | 25.5 | 1.0× | 4.5 | 7.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.9 | 2.6 | 3.1 | 0.5× | 2.3 | 5.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 10.2 | 9.9 | 10.5 | — | 8.8 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 15.0 | 13.9 | 15.4 | — | 13.7 | 10.1 |
| rtk test | 7 | 118 | 125 | — | 14% | 20.2 | 19.4 | 40.2 | — | 17.8 | 14.7 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 21.0 | 20.0 | 21.5 | — | 20.8 | 15.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 28.5 | 26.7 | 29.1 | — | 26.5 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 10.4 | 10.3 | 10.6 | — | 9.8 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 15.1 | 14.3 | 15.1 | — | 33.0 | 10.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 13.2 | 12.0 | 17.2 | — | 32.1 | 10.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 30.5 | 30.4 | 33.2 | — | 53.1 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 82.9 | 79.8 | 84.1 | — | 78.8 | 21.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 59.8 | 58.9 | 61.3 | — | 58.1 | 15.7 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 15.5 | 15.1 | 16.0 | 1.2× | 41.2 | 5.6 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.9 | 4.8 | 5.6 | — | 4.3 | 9.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.7 | 4.5 | 4.8 | — | 4.2 | 9.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.1 | 8.0 | 8.7 | — | 6.2 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 8.4 | 8.2 | 8.8 | — | 6.8 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.7 | 6.5 | 6.7 | — | 5.2 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 4.1 | 3.3 | 7.8 | — | 4.1 | 7.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 12.5 | 6.8 | 21.1 | — | 8.3 | 9.7 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 8.7 | 7.0 | 17.9 | — | 7.9 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 9.4 | 8.2 | 9.9 | — | 13.4 | 7.0 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 8.4 | 8.3 | 9.3 | 0.9× | 13.2 | 7.3 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 6.5 | 6.4 | 7.2 | 0.7× | 10.4 | 5.9 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 13.1 | 12.1 | 14.2 | 1.4× | 15.8 | 9.4 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 13.1 | 13.0 | 13.9 | — | 23.3 | 8.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 9.5 | 8.8 | 9.7 | 0.7× | 14.1 | 6.0 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 16.7 | 16.3 | 17.6 | 1.3× | 19.8 | 14.1 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.1 | 5.1 | 6.0 | — | 5.5 | 7.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.7 | 4.7 | 6.5 | 0.9× | 5.5 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.1 | 2.9 | 3.4 | 0.6× | 2.9 | 5.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 11.9 | 10.7 | 12.1 | — | 10.5 | 10.2 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 17.7 | 16.4 | 17.9 | — | 16.4 | 10.3 |
| rtk test | 7 | 127 | 134 | — | 14% | 23.7 | 23.6 | 25.0 | — | 23.2 | 16.2 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 28.6 | 27.5 | 30.4 | — | 33.7 | 16.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 178 | 176 | 180 | — | 177 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 11.3 | 11.2 | 11.9 | — | 10.9 | 9.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 252 | 244 | 253 | — | 252 | 31.7 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 251 | 248 | 253 | — | 254 | 31.6 |
| raw pytest | 4 | 408 | 412 | — | 100% | 252 | 246 | 252 | — | 249 | 31.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 23.8 | 22.6 | 25.1 | — | 30.3 | 17.2 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 35.2 | 34.0 | 35.4 | — | 41.2 | 17.3 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 20.6 | 19.2 | 20.7 | — | 27.9 | 17.3 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 85.1 | 79.8 | 86.8 | — | 94.9 | 49.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 81.2 | 76.9 | 81.9 | — | 92.5 | 49.4 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 621 | 613 | 635 | — | 1,311 | 248.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 627 | 616 | 628 | — | 1,309 | 248.2 |
| raw tsc | 5 | 77 | 82 | — | 100% | 621 | 610 | 623 | — | 1,329 | 247.2 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 151 | 139 | 154 | — | 198 | 85.7 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 151 | 145 | 157 | — | 196 | 88.7 |
| raw eslint | 2 | 130 | 132 | — | 100% | 139 | 138 | 141 | — | 181 | 85.6 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 734 | 741 | — | 100% | 1,318 | 1,298 | 1,318 | — | 3,824 | 125.5 |
| rtk vitest ¹ | 5 | 43 | 48 | — | 0% | 1,329 | 1,313 | 1,334 | — | 3,807 | 124.2 |
| raw vitest | 3 | 1,415 | 1,418 | — | 100% | 1,351 | 1,315 | 1,368 | — | 3,858 | 125.9 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 803 | 676 | 821 | — | 1,859 | 132.7 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 749 | 685 | 755 | — | 1,787 | 137.5 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 693 | 683 | 775 | — | 1,804 | 133.6 |
| rtk jest | 3 | 1,506 | 1,509 | — | 100% | 627 | 610 | 705 | — | 1,715 | 134.8 |
| raw npm test | 2 | 752 | 754 | — | 100% | 773 | 673 | 777 | — | 1,814 | 136.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 134 | 176 | — | 4/4 PNGs | 572 | 540 | 665 | — | 832 | 221.8 |
| agent-browser (12 calls) ¹ | 113 | 148 | 261 | — | 4/4 PNGs | 771 | 751 | 780 | — | 1,255 | 224.0 |
| agent-browser batch (1 call) | 119 | 148 | 267 | — | 4/4 PNGs | 713 | 674 | 715 | — | 1,195 | 223.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 390 | 358 | 411 | — | 686 | 219.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 404 | 393 | 411 | — | 785 | 219.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 625 | 596 | 632 | — | 1,079 | 222.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 570 | 552 | 571 | — | 996 | 222.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 106 | — | 3.5 | 7.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 391 | 361 | 425 | — | 660 | 220.2 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 630 | 588 | 643 | — | 1,114 | 223.4 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 550 | 538 | 574 | — | 977 | 222.0 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 368 | 364 | 397 | — | 672 | 219.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 597 | 567 | 615 | — | 1,041 | 222.3 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 585 | 556 | 589 | — | 1,028 | 223.0 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 382 | 377 | 383 | — | 658 | 219.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 624 | 592 | 631 | — | 1,130 | 223.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 604 | 548 | 608 | — | 1,017 | 222.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.9 | 9.0 |
| console | 4.3 | 9.4 |
| screenshot #card | 32.9 | 33.8 |

#### Tasks only one side has a command for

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
