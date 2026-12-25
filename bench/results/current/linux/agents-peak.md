# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.36; commit: 869656d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.9 | 4.7 | 4.9 | — | 4.3 | 9.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.4 | 4.3 | 4.8 | — | 4.0 | 9.1 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 12.9 | 12.6 | 32.1 | 2.9× | 10.7 | 12.5 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 24.8 | 21.2 | 48.7 | — | 15.6 | 15.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 14.2 | 13.7 | 14.4 | 3.2× | 11.7 | 14.1 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 6.4 | 6.4 | 6.5 | 1.5× | 6.1 | 5.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.4 | 4.1 | 4.6 | — | 3.6 | 8.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.8 | 3.6 | 4.4 | — | 3.4 | 8.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 6.7 | 6.3 | 10.9 | — | 5.5 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.1 | 6.9 | 28.0 | — | 6.1 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 8.6 | 6.2 | 20.3 | — | 4.8 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.1 | 3.1 | 3.3 | — | 2.6 | 7.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.5 | 6.0 | 6.7 | — | 4.8 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.4 | 6.3 | 6.8 | — | 4.3 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 6.8 | 6.3 | 19.4 | — | 5.9 | 7.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 5.9 | 5.9 | 6.2 | 0.9× | 5.5 | 7.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 4.3 | 4.2 | 4.6 | 0.6× | 3.9 | 5.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 11.3 | 9.7 | 35.4 | 1.7× | 8.6 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 6.9 | 6.3 | 7.5 | — | 7.9 | 7.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 4.5 | 4.3 | 5.3 | 0.7× | 4.2 | 5.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 11.5 | 10.5 | 28.3 | 1.7× | 9.2 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 4.7 | 4.6 | 4.9 | — | 4.3 | 7.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.4 | 4.3 | 4.7 | 0.9× | 4.1 | 7.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.6 | 2.6 | 26.7 | 0.6× | 2.1 | 5.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 9.7 | 9.5 | 9.8 | — | 8.1 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 13.7 | 13.6 | 13.8 | — | 12.6 | 9.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 18.3 | 18.2 | 39.6 | — | 16.9 | 14.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 19.7 | 18.3 | 20.5 | — | 19.2 | 15.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 26.5 | 26.5 | 31.5 | — | 25.2 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 9.7 | 9.7 | 9.8 | — | 9.2 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 14.7 | 14.4 | 15.4 | — | 32.1 | 10.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 12.4 | 12.3 | 12.7 | — | 30.0 | 9.9 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 30.7 | 30.5 | 31.0 | — | 50.4 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 81.1 | 80.6 | 81.5 | — | 77.5 | 21.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 58.6 | 58.1 | 59.1 | — | 57.0 | 15.7 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 15.9 | 15.8 | 16.0 | 1.3× | 39.2 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.9 | 4.8 | 5.0 | — | 4.4 | 9.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.5 | 4.5 | 5.0 | — | 4.2 | 8.8 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 7.4 | 7.1 | 8.3 | — | 6.1 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 8.0 | 7.8 | 9.3 | — | 6.7 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.7 | 6.3 | 11.0 | — | 4.9 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.8 | 2.7 | 2.9 | — | 2.3 | 7.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.2 | 5.6 | 6.3 | — | 4.7 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.8 | 6.3 | 6.8 | — | 4.9 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 9.5 | 8.4 | 9.9 | — | 13.1 | 6.8 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 7.9 | 7.7 | 8.8 | 0.8× | 12.0 | 7.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 6.5 | 6.1 | 7.5 | 0.7× | 10.4 | 5.9 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 11.8 | 11.8 | 13.8 | 1.2× | 15.1 | 9.2 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 12.7 | 11.8 | 13.1 | — | 22.3 | 7.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 9.2 | 8.9 | 10.3 | 0.7× | 13.3 | 6.0 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 17.0 | 16.0 | 18.4 | 1.3× | 18.8 | 14.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.2 | 4.9 | 5.6 | — | 5.5 | 7.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.8 | 4.8 | 5.2 | 0.9× | 5.2 | 7.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.1 | 2.9 | 3.1 | 0.6× | 2.8 | 6.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 11.6 | 9.9 | 11.8 | — | 9.8 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 17.5 | 17.4 | 17.6 | — | 16.2 | 9.7 |
| rtk test | 7 | 127 | 134 | — | 14% | 23.5 | 20.9 | 24.6 | — | 22.3 | 16.2 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 31.6 | 30.4 | 45.7 | — | 38.1 | 16.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 177 | 177 | 192 | — | 181 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 11.7 | 11.6 | 11.8 | — | 11.1 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 124 | 132 | — | 100% | 244 | 243 | 245 | — | 245 | 31.6 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 249 | 237 | 250 | — | 248 | 31.6 |
| raw pytest | 4 | 407 | 411 | — | 100% | 243 | 237 | 245 | — | 242 | 31.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 23.8 | 22.5 | 23.8 | — | 30.3 | 17.3 |
| rtk cargo test | 4 | 211 | 215 | — | 100% | 34.7 | 33.0 | 34.8 | — | 40.5 | 17.2 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 20.6 | 19.7 | 21.4 | — | 28.0 | 17.3 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 86.6 | 84.5 | 86.7 | — | 97.7 | 50.0 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 78.2 | 69.9 | 86.2 | — | 90.9 | 50.0 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 618 | 601 | 628 | — | 1,293 | 246.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 630 | 625 | 632 | — | 1,322 | 253.1 |
| raw tsc | 5 | 77 | 82 | — | 100% | 622 | 602 | 623 | — | 1,302 | 251.2 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 151 | 144 | 152 | — | 195 | 90.1 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 144 | 142 | 149 | — | 186 | 86.0 |
| raw eslint | 2 | 127 | 129 | — | 100% | 139 | 130 | 147 | — | 181 | 85.5 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 731 | 738 | — | 100% | 1,255 | 1,247 | 1,255 | — | 3,570 | 125.7 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,278 | 1,248 | 1,288 | — | 3,660 | 124.5 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,250 | 1,243 | 1,251 | — | 3,593 | 127.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 167 | 173 | — | 100% | 663 | 658 | 664 | — | 1,689 | 136.6 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 656 | 641 | 661 | — | 1,723 | 137.3 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 672 | 643 | 729 | — | 1,683 | 134.5 |
| rtk jest | 3 | 1,504 | 1,507 | — | 100% | 585 | 582 | 619 | — | 1,648 | 136.0 |
| raw npm test | 2 | 752 | 754 | — | 100% | 649 | 634 | 654 | — | 1,670 | 135.4 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 621 | 511 | 626 | — | 746 | 222.2 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 760 | 706 | 778 | — | 1,149 | 224.7 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 690 | 661 | 690 | — | 1,085 | 224.5 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 354 | 340 | 365 | — | 622 | 219.8 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 379 | 360 | 401 | — | 663 | 218.3 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 589 | 563 | 598 | — | 1,017 | 222.3 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 540 | 527 | 583 | — | 946 | 220.1 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 2.9 | 7.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 354 | 326 | 354 | — | 606 | 219.7 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 565 | 541 | 574 | — | 982 | 222.6 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 531 | 522 | 539 | — | 910 | 220.3 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 342 | 337 | 349 | — | 600 | 220.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 562 | 544 | 563 | — | 937 | 222.6 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 534 | 519 | 543 | — | 884 | 221.7 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 362 | 347 | 375 | — | 606 | 220.1 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 568 | 541 | 570 | — | 946 | 222.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 564 | 530 | 564 | — | 942 | 222.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.7 | 9.6 |
| console | 3.7 | 9.6 |
| screenshot #card | 26.0 | 46.1 |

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
