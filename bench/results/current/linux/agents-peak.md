# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: c1bbbcb; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.2 | 4.1 | 4.5 | — | 4.4 | 9.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.2 | 4.1 | 4.4 | — | 3.7 | 9.4 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 15.1 | 13.2 | 15.1 | 3.6× | 12.8 | 10.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 24.6 | 24.5 | 24.9 | — | 17.4 | 15.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 10.6 | 10.3 | 11.9 | 2.5× | 9.5 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 6.4 | 6.4 | 7.5 | 1.5× | 6.5 | 5.5 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.6 | 4.2 | 5.9 | — | 3.8 | 9.3 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 4.3 | 4.2 | 4.7 | — | 3.8 | 9.2 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.9 | 7.4 | 10.3 | — | 6.9 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.0 | 7.7 | 8.8 | — | 5.7 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 5.9 | 5.7 | 9.1 | — | 4.3 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.0 | 2.9 | 3.1 | — | 2.3 | 8.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.4 | 7.4 | 9.2 | — | 5.7 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.8 | 6.2 | 7.9 | — | 5.1 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 7.0 | 7.0 | 8.0 | — | 6.7 | 7.7 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 6.6 | 6.2 | 7.0 | 0.9× | 6.0 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 4.5 | 4.4 | 4.6 | 0.6× | 3.9 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 10.8 | 9.4 | 10.9 | 1.5× | 9.0 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 7.8 | 6.4 | 8.9 | — | 9.0 | 8.5 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 4.9 | 4.7 | 6.2 | 0.6× | 4.7 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 10.7 | 9.8 | 11.4 | 1.4× | 9.2 | 9.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.2 | 5.1 | 5.3 | — | 4.7 | 8.3 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.4 | 4.4 | 6.4 | 0.8× | 4.2 | 8.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.5 | 2.4 | 2.6 | 0.5× | 2.0 | 5.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 9.9 | 9.4 | 11.2 | — | 8.6 | 10.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 17.5 | 17.5 | 17.5 | — | 16.2 | 9.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 23.8 | 22.8 | 28.0 | — | 22.2 | 14.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 23.0 | 20.9 | 25.0 | — | 23.3 | 11.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 36.9 | 36.3 | 37.2 | — | 35.2 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 12.5 | 12.3 | 12.9 | — | 11.9 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 19.2 | 18.4 | 21.0 | — | 35.9 | 11.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 14.2 | 14.1 | 14.3 | — | 30.4 | 10.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 35.7 | 34.6 | 35.8 | — | 58.6 | 15.6 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 84.1 | 83.5 | 86.4 | — | 81.2 | 21.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 49.2 | 48.5 | 49.9 | — | 48.1 | 15.6 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 18.0 | 17.1 | 18.6 | 1.3× | 43.8 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 6.4 | 6.2 | 6.6 | — | 5.7 | 9.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 6.4 | 5.7 | 6.6 | — | 5.5 | 9.6 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.6 | 8.6 | 9.8 | — | 7.5 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.9 | 9.7 | 10.7 | — | 7.8 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.6 | 6.1 | 9.3 | — | 4.8 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.9 | 2.8 | 3.1 | — | 2.2 | 8.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.2 | 5.2 | 7.2 | — | 4.3 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.3 | 6.1 | 7.5 | — | 5.3 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 8.3 | 8.0 | 9.3 | — | 11.7 | 7.8 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 7.4 | 7.3 | 7.9 | 0.9× | 11.6 | 7.9 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 5.8 | 5.8 | 6.2 | 0.7× | 9.8 | 5.9 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 14.2 | 13.7 | 15.1 | 1.7× | 16.5 | 9.2 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 13.0 | 11.9 | 13.2 | — | 21.7 | 8.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 9.2 | 9.0 | 9.9 | 0.7× | 13.2 | 5.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 17.9 | 17.5 | 19.9 | 1.4× | 20.3 | 9.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.6 | 5.6 | 5.9 | — | 6.1 | 8.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 5.4 | 5.1 | 5.7 | 1.0× | 5.9 | 8.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.6 | 3.3 | 3.8 | 0.6× | 3.3 | 5.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 12.9 | 12.4 | 13.3 | — | 11.8 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 24.3 | 24.2 | 24.4 | — | 23.3 | 9.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 29.9 | 29.8 | 32.1 | — | 30.2 | 16.2 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 38.1 | 37.7 | 42.0 | — | 47.2 | 16.5 |
| rtk summary | 7 | 127 | 134 | — | 57% | 275 | 273 | 282 | — | 275 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 16.4 | 16.2 | 18.1 | — | 16.1 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 378 | 371 | 384 | — | 381 | 31.8 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 383 | 375 | 384 | — | 383 | 31.6 |
| raw pytest | 4 | 407 | 411 | — | 100% | 376 | 368 | 381 | — | 376 | 31.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 29.3 | 28.6 | 29.4 | — | 38.0 | 17.4 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 40.8 | 38.2 | 42.1 | — | 49.4 | 17.4 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 25.6 | 24.8 | 25.9 | — | 36.0 | 17.4 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 125 | 121 | 130 | — | 144 | 49.9 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 114 | 110 | 117 | — | 134 | 49.9 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 956 | 946 | 956 | — | 1,989 | 246.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 952 | 944 | 959 | — | 1,982 | 245.3 |
| raw tsc | 5 | 77 | 82 | — | 100% | 939 | 925 | 942 | — | 1,959 | 247.3 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 219 | 207 | 222 | — | 283 | 89.7 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 225 | 212 | 225 | — | 289 | 89.6 |
| raw eslint | 2 | 127 | 129 | — | 100% | 214 | 205 | 216 | — | 277 | 86.2 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 733 | 740 | — | 100% | 1,981 | 1,958 | 1,982 | — | 5,664 | 125.3 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,974 | 1,963 | 1,993 | — | 5,674 | 123.7 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 1,967 | 1,945 | 1,983 | — | 5,655 | 124.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 164 | 170 | — | 100% | 1,142 | 1,061 | 1,153 | — | 2,772 | 135.2 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,128 | 1,077 | 1,131 | — | 2,798 | 134.9 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 1,132 | 1,065 | 1,142 | — | 2,758 | 133.2 |
| rtk jest | 3 | 1,505 | 1,508 | — | 100% | 997 | 956 | 1,037 | — | 2,626 | 133.8 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,056 | 1,047 | 1,130 | — | 2,722 | 134.6 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 715 | 618 | 740 | — | 1,072 | 221.8 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 901 | 869 | 910 | — | 1,640 | 224.3 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 832 | 814 | 844 | — | 1,573 | 225.0 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 462 | 448 | 481 | — | 892 | 220.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 530 | 508 | 535 | — | 974 | 220.4 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 726 | 696 | 728 | — | 1,385 | 223.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 674 | 643 | 692 | — | 1,256 | 221.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 106 | — | 3.0 | 7.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 448 | 439 | 459 | — | 880 | 220.4 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 686 | 656 | 695 | — | 1,313 | 221.5 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 644 | 638 | 677 | — | 1,248 | 221.4 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 465 | 449 | 466 | — | 884 | 220.3 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 697 | 678 | 706 | — | 1,353 | 222.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 668 | 657 | 675 | — | 1,276 | 222.9 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 461 | 452 | 464 | — | 872 | 221.4 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 692 | 679 | 714 | — | 1,335 | 223.1 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 673 | 644 | 677 | — | 1,262 | 223.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 5.8 | 12.9 |
| console | 4.1 | 13.0 |
| screenshot #card | 33.0 | 50.3 |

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
