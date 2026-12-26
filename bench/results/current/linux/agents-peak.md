# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1021-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.36; commit: 91f2693; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 3.1 | 3.0 | 3.2 | — | 2.8 | 9.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 3.0 | 2.9 | 3.0 | — | 2.7 | 9.1 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 8.1 | 7.8 | 8.4 | 2.7× | 7.4 | 10.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 12.8 | 12.0 | 14.6 | — | 10.2 | 11.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 7.7 | 6.7 | 8.3 | 2.6× | 6.9 | 10.5 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 5.9 | 4.6 | 6.5 | 2.0× | 4.5 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.1 | 2.9 | 3.2 | — | 2.6 | 8.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.1 | 3.0 | 3.5 | — | 2.8 | 9.1 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 4.6 | 4.5 | 4.8 | — | 3.9 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 5.0 | 3.9 | 5.2 | — | 3.7 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 3.3 | 3.1 | 4.7 | — | 2.9 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.2 | 1.8 | 2.4 | — | 1.7 | 7.4 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 4.3 | 4.2 | 5.7 | — | 3.4 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 4.3 | 4.0 | 4.8 | — | 3.3 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 4.5 | 4.4 | 4.5 | — | 4.1 | 6.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 4.4 | 4.1 | 4.7 | 1.0× | 4.0 | 7.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 3.0 | 3.0 | 3.2 | 0.7× | 2.7 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 6.4 | 5.4 | 6.9 | 1.4× | 5.5 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 5.1 | 4.6 | 6.1 | — | 6.1 | 7.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 3.3 | 3.2 | 4.7 | 0.6× | 3.0 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 6.8 | 6.0 | 7.0 | 1.3× | 5.9 | 9.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 3.5 | 3.0 | 3.7 | — | 2.9 | 7.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 3.3 | 3.2 | 3.4 | 0.9× | 3.1 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 1.9 | 1.9 | 2.0 | 0.6× | 1.6 | 5.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 6.6 | 6.4 | 6.9 | — | 5.5 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 13.0 | 12.9 | 13.1 | — | 12.1 | 10.0 |
| rtk test | 7 | 118 | 125 | — | 14% | 14.0 | 14.0 | 14.4 | — | 12.8 | 14.5 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 14.1 | 13.7 | 15.6 | — | 15.5 | 11.3 |
| rtk summary | 7 | 117 | 124 | — | 57% | 26.0 | 25.0 | 27.3 | — | 25.2 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 8.9 | 8.8 | 9.0 | — | 8.5 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 12.8 | 12.0 | 13.4 | — | 22.3 | 10.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 10.2 | 9.1 | 10.9 | — | 19.7 | 9.9 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 22.7 | 21.8 | 23.8 | — | 36.7 | 15.6 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 60.2 | 60.0 | 63.2 | — | 58.4 | 21.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 34.1 | 33.9 | 35.3 | — | 33.6 | 15.5 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 11.4 | 11.3 | 12.0 | 1.1× | 27.7 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.1 | 4.0 | 4.1 | — | 3.7 | 9.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.0 | 4.0 | 4.1 | — | 3.7 | 8.8 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 5.5 | 4.8 | 5.6 | — | 4.6 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 6.2 | 5.5 | 6.3 | — | 4.7 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 3.4 | 3.3 | 3.5 | — | 2.7 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.1 | 2.1 | 2.4 | — | 1.8 | 7.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 4.0 | 3.8 | 4.8 | — | 3.0 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 3.8 | 3.3 | 4.1 | — | 3.1 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 5.1 | 4.9 | 5.3 | — | 7.2 | 7.0 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 4.8 | 4.8 | 5.5 | 0.9× | 7.3 | 7.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 4.1 | 3.9 | 4.2 | 0.8× | 6.0 | 6.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 7.5 | 7.3 | 7.6 | 1.5× | 9.2 | 9.2 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 7.7 | 7.4 | 7.8 | — | 13.8 | 8.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 5.5 | 5.4 | 5.5 | 0.7× | 7.4 | 6.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 8.9 | 8.8 | 9.5 | 1.2× | 10.5 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 3.9 | 3.7 | 4.3 | — | 4.4 | 7.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 3.7 | 3.7 | 3.8 | 1.0× | 4.2 | 7.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.5 | 2.5 | 2.6 | 0.7× | 2.5 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 7.5 | 7.3 | 10.6 | — | 7.2 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 18.3 | 18.3 | 19.4 | — | 18.1 | 9.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 21.6 | 20.4 | 24.8 | — | 22.5 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 27.1 | 26.5 | 27.8 | — | 31.5 | 16.4 |
| rtk summary | 7 | 127 | 134 | — | 57% | 218 | 217 | 222 | — | 218 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 12.5 | 12.2 | 12.7 | — | 12.0 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 125 | 133 | — | 100% | 282 | 281 | 282 | — | 283 | 31.9 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 276 | 275 | 276 | — | 277 | 31.8 |
| raw pytest | 4 | 407 | 411 | — | 100% | 276 | 272 | 277 | — | 275 | 31.9 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 19.9 | 19.8 | 19.9 | — | 26.7 | 17.3 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 27.1 | 25.4 | 28.5 | — | 31.3 | 17.3 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 17.5 | 16.8 | 17.9 | — | 23.9 | 17.4 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 89.0 | 78.9 | 91.5 | — | 98.4 | 49.8 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 79.9 | 75.7 | 83.8 | — | 93.5 | 49.9 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 660 | 653 | 663 | — | 1,445 | 250.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 675 | 660 | 676 | — | 1,455 | 248.4 |
| raw tsc | 5 | 77 | 82 | — | 100% | 658 | 653 | 662 | — | 1,440 | 249.9 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 159 | 151 | 161 | — | 207 | 88.3 |
| rtk lint eslint | 5 | 107 | 112 | — | 100% | 154 | 151 | 154 | — | 203 | 85.5 |
| raw eslint | 2 | 127 | 129 | — | 100% | 152 | 149 | 152 | — | 201 | 85.9 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 731 | 738 | — | 100% | 1,363 | 1,344 | 1,366 | — | 3,856 | 127.9 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,327 | 1,320 | 1,341 | — | 3,811 | 125.3 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,346 | 1,331 | 1,358 | — | 3,877 | 127.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 798 | 745 | 808 | — | 1,905 | 135.4 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 803 | 716 | 804 | — | 1,894 | 135.0 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 808 | 739 | 813 | — | 1,894 | 134.3 |
| rtk jest | 3 | 1,505 | 1,508 | — | 100% | 733 | 722 | 734 | — | 1,796 | 135.9 |
| raw npm test | 2 | 752 | 754 | — | 100% | 800 | 725 | 809 | — | 1,881 | 136.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 493 | 469 | 503 | — | 698 | 222.1 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 709 | 702 | 726 | — | 1,096 | 223.6 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 677 | 598 | 696 | — | 1,058 | 224.5 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 329 | 327 | 330 | — | 576 | 221.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 353 | 336 | 359 | — | 652 | 220.9 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 572 | 535 | 575 | — | 921 | 224.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 543 | 482 | 548 | — | 857 | 222.7 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 2.8 | 7.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 310 | 307 | 318 | — | 552 | 220.5 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 504 | 476 | 533 | — | 864 | 222.3 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 463 | 450 | 485 | — | 819 | 222.7 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 317 | 300 | 317 | — | 556 | 221.1 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 549 | 483 | 557 | — | 900 | 224.0 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 476 | 460 | 478 | — | 822 | 222.0 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 333 | 316 | 335 | — | 550 | 221.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 502 | 471 | 545 | — | 872 | 222.4 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 471 | 462 | 526 | — | 836 | 220.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.8 | 8.4 |
| console | 3.8 | 9.0 |
| screenshot #card | 33.0 | 33.6 |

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
