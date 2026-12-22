# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1021-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.34; commit: d45fd4d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 3.2 | 3.0 | 3.5 | — | 3.4 | 10.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 3.0 | 2.9 | 3.2 | — | 2.7 | 9.7 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 8.5 | 8.2 | 9.1 | 2.8× | 8.1 | 10.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 13.2 | 12.8 | 13.7 | — | 10.6 | 11.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 7.2 | 7.1 | 8.9 | 2.4× | 7.1 | 10.5 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 4.9 | 4.5 | 5.2 | 1.6× | 4.4 | 5.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.0 | 2.9 | 3.7 | — | 2.8 | 9.3 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.9 | 2.8 | 2.9 | — | 2.5 | 9.2 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 5.5 | 4.9 | 5.5 | — | 4.1 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 5.6 | 4.6 | 6.2 | — | 4.0 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 3.9 | 3.2 | 4.4 | — | 2.7 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 1.9 | 1.9 | 3.3 | — | 1.7 | 8.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 4.6 | 4.4 | 5.9 | — | 3.5 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 3.7 | 3.4 | 4.5 | — | 3.1 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 4.9 | 4.6 | 5.5 | — | 4.3 | 7.6 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 4.2 | 4.2 | 4.8 | 0.9× | 4.1 | 7.6 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 3.1 | 3.0 | 3.1 | 0.6× | 2.8 | 5.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 6.1 | 5.8 | 7.9 | 1.2× | 5.9 | 9.4 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 5.0 | 4.8 | 5.5 | — | 6.2 | 8.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 3.3 | 3.3 | 4.4 | 0.7× | 3.1 | 5.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 6.5 | 6.3 | 7.4 | 1.3× | 6.0 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 3.4 | 3.1 | 3.8 | — | 3.1 | 8.3 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 3.5 | 3.2 | 3.6 | 1.0× | 3.1 | 8.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 1.9 | 1.8 | 2.3 | 0.5× | 1.6 | 5.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 7.1 | 6.8 | 7.2 | — | 6.3 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 13.3 | 13.2 | 14.3 | — | 12.7 | 9.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 15.7 | 15.5 | 16.1 | — | 14.2 | 12.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 13.6 | 13.4 | 16.8 | — | 15.3 | 11.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 25.8 | 25.8 | 27.4 | — | 25.6 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 9.5 | 9.4 | 9.6 | — | 9.2 | 9.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 15.4 | 15.3 | 16.3 | — | 26.1 | 11.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 11.2 | 10.8 | 11.7 | — | 21.2 | 10.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 24.1 | 22.7 | 24.4 | — | 39.2 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 63.0 | 62.4 | 64.1 | — | 61.3 | 21.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 39.0 | 38.5 | 39.3 | — | 37.9 | 15.5 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 12.4 | 12.1 | 12.8 | 1.1× | 29.2 | 5.4 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.2 | 4.2 | 4.4 | — | 3.9 | 9.6 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.1 | 4.1 | 4.6 | — | 3.9 | 9.6 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 5.6 | 5.3 | 5.8 | — | 4.9 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 6.2 | 5.7 | 6.5 | — | 5.4 | 11.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 4.2 | 3.9 | 4.8 | — | 3.5 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.0 | 2.0 | 2.2 | — | 1.7 | 8.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 4.5 | 3.9 | 4.8 | — | 3.1 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 3.9 | 3.4 | 4.0 | — | 3.1 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 67.4 | 67.1 | 69.0 | — | 71.3 | 35.8 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 67.7 | 67.2 | 68.3 | 1.0× | 70.8 | 36.0 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 66.5 | 66.5 | 67.3 | 1.0× | 69.7 | 35.9 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 73.2 | 71.5 | 73.2 | 1.1× | 74.0 | 35.8 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 69.8 | 68.9 | 69.8 | — | 77.2 | 35.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 67.2 | 66.6 | 67.4 | 1.0× | 70.3 | 35.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 73.0 | 72.1 | 81.2 | 1.0× | 77.2 | 35.8 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 3.9 | 3.8 | 3.9 | — | 4.3 | 8.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 3.7 | 3.6 | 3.9 | 1.0× | 4.2 | 8.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.4 | 2.4 | 2.5 | 0.6× | 2.4 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 8.2 | 7.5 | 9.1 | — | 7.7 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 19.0 | 18.2 | 19.1 | — | 17.8 | 10.1 |
| rtk test | 7 | 127 | 134 | — | 14% | 21.1 | 20.0 | 21.7 | — | 21.1 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 28.1 | 26.1 | 29.0 | — | 31.8 | 16.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 220 | 219 | 225 | — | 220 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 12.5 | 12.4 | 12.7 | — | 12.1 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 121 | 129 | — | 100% | 280 | 279 | 280 | — | 281 | 32.0 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 280 | 278 | 281 | — | 280 | 31.9 |
| raw pytest | 4 | 406 | 410 | — | 100% | 277 | 275 | 278 | — | 276 | 31.9 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 125 | 131 | — | 100% | 19.8 | 19.6 | 19.8 | — | 26.5 | 17.6 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 26.1 | 24.5 | 26.4 | — | 30.4 | 17.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 17.2 | 17.0 | 17.2 | — | 23.7 | 17.6 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 89.8 | 84.6 | 91.0 | — | 102 | 49.7 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 85.6 | 82.3 | 89.2 | — | 98.4 | 49.9 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 660 | 656 | 672 | — | 1,447 | 248.1 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 673 | 661 | 673 | — | 1,453 | 250.7 |
| raw tsc | 5 | 77 | 82 | — | 100% | 659 | 653 | 664 | — | 1,437 | 248.5 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 159 | 152 | 160 | — | 210 | 89.0 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 155 | 154 | 159 | — | 205 | 85.7 |
| raw eslint | 2 | 124 | 126 | — | 100% | 152 | 148 | 153 | — | 200 | 85.8 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 724 | 731 | — | 100% | 1,376 | 1,365 | 1,380 | — | 3,940 | 126.2 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 1,377 | 1,364 | 1,380 | — | 3,937 | 124.6 |
| raw vitest | 3 | 1,407 | 1,410 | — | 100% | 1,379 | 1,361 | 1,387 | — | 3,947 | 125.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | — | 100% | 821 | 810 | 827 | — | 1,923 | 135.7 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 816 | 808 | 820 | — | 1,918 | 136.9 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 804 | 729 | 817 | — | 1,908 | 135.1 |
| rtk jest | 3 | 1,503 | 1,506 | — | 100% | 740 | 733 | 744 | — | 1,817 | 135.6 |
| raw npm test | 2 | 752 | 754 | — | 100% | 812 | 803 | 812 | — | 1,904 | 135.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 477 | 458 | 568 | — | 668 | 221.8 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 697 | 643 | 702 | — | 1,060 | 223.9 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 661 | 649 | 664 | — | 1,015 | 225.0 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 327 | 312 | 328 | — | 556 | 221.0 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 342 | 322 | 352 | — | 617 | 220.0 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 532 | 529 | 544 | — | 857 | 221.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 517 | 461 | 517 | — | 817 | 221.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 104 | 105 | — | 2.6 | 7.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 304 | 298 | 305 | — | 522 | 221.4 |
| agent-browser (4 calls) | 32 | 156 | 188 | — | 100% | 467 | 462 | 538 | — | 826 | 222.4 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 477 | 455 | 499 | — | 804 | 222.0 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 305 | 302 | 308 | — | 544 | 221.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 491 | 466 | 529 | — | 832 | 222.1 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 507 | 456 | 529 | — | 820 | 222.8 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 314 | 307 | 317 | — | 532 | 221.7 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 493 | 464 | 505 | — | 834 | 222.6 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 515 | 453 | 524 | — | 816 | 221.7 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.3 | 6.5 |
| console | 2.5 | 7.7 |
| screenshot #card | 41.2 | 49.7 |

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
