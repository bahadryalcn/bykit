# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.39; commit: 8fd6cee; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 5.2 | 4.4 | 5.3 | — | 4.1 | 9.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.3 | 4.0 | 4.7 | — | 3.6 | 9.3 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 13.9 | 12.7 | 15.0 | 3.2× | 11.5 | 10.5 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 26.3 | 25.8 | 26.3 | — | 16.2 | 15.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 11.2 | 11.0 | 11.8 | 2.6× | 9.0 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 7.1 | 6.2 | 7.3 | 1.6× | 6.1 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.4 | 4.0 | 4.8 | — | 3.6 | 8.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 4.4 | 4.0 | 7.4 | — | 3.7 | 8.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.0 | 7.2 | 8.3 | — | 5.8 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.9 | 8.0 | 9.2 | — | 5.7 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.6 | 6.4 | 7.2 | — | 4.1 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.0 | 2.9 | 3.1 | — | 2.3 | 7.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.4 | 6.2 | 9.4 | — | 4.4 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 8.5 | 7.7 | 9.8 | — | 5.1 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 5.9 | 5.8 | 6.0 | — | 5.3 | 7.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 5.7 | 5.7 | 6.0 | 1.0× | 5.2 | 7.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 4.2 | 4.2 | 4.2 | 0.7× | 3.5 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 11.8 | 11.5 | 11.9 | 2.0× | 9.4 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 6.5 | 6.2 | 7.3 | — | 7.6 | 8.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 4.6 | 4.4 | 4.6 | 0.7× | 3.9 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 11.4 | 10.4 | 11.8 | 1.8× | 9.0 | 9.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 4.3 | 4.3 | 4.4 | — | 3.9 | 7.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.2 | 4.1 | 4.5 | 1.0× | 3.7 | 7.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.6 | 2.5 | 2.7 | 0.6× | 1.9 | 5.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 10.3 | 10.2 | 10.5 | — | 8.0 | 10.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 16.9 | 16.7 | 17.9 | — | 16.0 | 9.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 23.4 | 21.8 | 26.9 | — | 20.8 | 14.7 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 23.3 | 20.7 | 26.7 | — | 23.0 | 11.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 35.4 | 34.7 | 41.6 | — | 34.5 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 12.8 | 12.3 | 12.9 | — | 11.7 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 16.6 | 15.6 | 17.0 | — | 32.1 | 10.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 12.7 | 12.4 | 13.1 | — | 28.7 | 10.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 33.4 | 33.4 | 41.0 | — | 53.9 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 87.6 | 86.3 | 88.6 | — | 79.8 | 21.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 51.5 | 51.2 | 53.7 | — | 48.6 | 15.7 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 17.9 | 16.8 | 18.0 | 1.4× | 41.8 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 5.9 | 5.8 | 6.4 | — | 5.3 | 8.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 5.8 | 5.7 | 5.9 | — | 5.1 | 9.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 10.6 | 9.0 | 12.2 | — | 7.0 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 11.8 | 10.1 | 13.1 | — | 7.5 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.2 | 6.3 | 7.7 | — | 4.5 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.0 | 2.8 | 3.0 | — | 2.3 | 7.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.4 | 7.1 | 8.9 | — | 4.5 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.2 | 5.8 | 7.8 | — | 4.3 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 84.2 | 83.6 | 85.5 | — | 88.4 | 35.9 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 84.6 | 84.5 | 85.4 | 1.0× | 88.3 | 35.9 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 82.8 | 82.5 | 82.9 | 1.0× | 86.6 | 35.8 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 91.9 | 91.8 | 99.5 | 1.1× | 95.1 | 35.9 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 88.8 | 88.3 | 90.4 | — | 98.9 | 35.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 85.4 | 84.5 | 85.8 | 1.0× | 88.3 | 35.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 94.0 | 93.0 | 107 | 1.1× | 99.0 | 35.9 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.3 | 5.1 | 5.4 | — | 5.6 | 7.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 5.1 | 5.0 | 5.5 | 1.0× | 5.5 | 7.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.4 | 3.4 | 3.7 | 0.6× | 3.2 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 14.2 | 12.0 | 14.5 | — | 10.4 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 24.5 | 23.7 | 24.6 | — | 22.8 | 9.7 |
| rtk test | 7 | 127 | 134 | — | 14% | 31.1 | 28.7 | 32.0 | — | 29.4 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 38.7 | 37.3 | 41.5 | — | 45.4 | 16.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 284 | 280 | 285 | — | 282 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 16.3 | 16.1 | 16.6 | — | 15.5 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 124 | 132 | — | 100% | 371 | 363 | 375 | — | 373 | 31.7 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 367 | 365 | 368 | — | 366 | 31.6 |
| raw pytest | 4 | 407 | 411 | — | 100% | 361 | 357 | 364 | — | 360 | 31.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 28.0 | 27.7 | 28.7 | — | 36.2 | 17.3 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 38.8 | 37.2 | 41.0 | — | 45.4 | 17.1 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 25.1 | 23.8 | 25.4 | — | 33.4 | 17.3 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 120 | 110 | 121 | — | 135 | 49.8 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 112 | 104 | 113 | — | 127 | 49.9 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 882 | 871 | 887 | — | 1,922 | 249.1 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 891 | 881 | 903 | — | 1,915 | 249.4 |
| raw tsc | 5 | 77 | 82 | — | 100% | 880 | 874 | 884 | — | 1,902 | 245.6 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 207 | 196 | 208 | — | 271 | 89.1 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 209 | 199 | 216 | — | 268 | 85.2 |
| raw eslint | 2 | 127 | 129 | — | 100% | 193 | 190 | 194 | — | 253 | 85.0 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 734 | 741 | — | 100% | 1,816 | 1,800 | 1,822 | — | 5,208 | 126.0 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,815 | 1,796 | 1,835 | — | 5,174 | 125.6 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 1,826 | 1,810 | 1,835 | — | 5,253 | 126.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 980 | 964 | 984 | — | 2,503 | 137.3 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 964 | 955 | 974 | — | 2,494 | 138.0 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 976 | 958 | 979 | — | 2,476 | 135.3 |
| rtk jest | 3 | 1,504 | 1,507 | — | 100% | 875 | 866 | 889 | — | 2,368 | 134.7 |
| raw npm test | 2 | 752 | 754 | — | 100% | 962 | 948 | 965 | — | 2,469 | 136.3 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 700 | 583 | 721 | — | 984 | 222.1 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 844 | 824 | 846 | — | 1,462 | 223.2 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 813 | 769 | 842 | — | 1,427 | 224.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 444 | 424 | 455 | — | 811 | 219.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 497 | 466 | 499 | — | 899 | 220.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 682 | 675 | 702 | — | 1,260 | 223.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 654 | 634 | 657 | — | 1,182 | 223.7 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 106 | — | 3.0 | 7.2 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 428 | 418 | 436 | — | 800 | 219.7 |
| agent-browser (4 calls) | 32 | 154 | 186 | — | 100% | 648 | 636 | 650 | — | 1,206 | 221.7 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 632 | 622 | 637 | — | 1,157 | 222.4 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 435 | 379 | 437 | — | 776 | 219.9 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 673 | 664 | 675 | — | 1,237 | 222.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 656 | 618 | 662 | — | 1,187 | 221.7 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 446 | 419 | 455 | — | 813 | 220.2 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 661 | 650 | 683 | — | 1,204 | 223.0 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 650 | 628 | 668 | — | 1,185 | 222.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 5.6 | 10.1 |
| console | 4.5 | 10.7 |
| screenshot #card | 32.4 | 33.8 |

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
