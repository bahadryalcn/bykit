# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1021-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.37; commit: 6d697ff; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 3.2 | 3.2 | 3.3 | — | 2.9 | 9.5 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 3.1 | 3.1 | 3.2 | — | 2.8 | 9.3 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 7.7 | 6.9 | 8.5 | 2.5× | 7.4 | 10.5 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 13.0 | 12.8 | 15.4 | — | 10.5 | 11.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 7.9 | 7.2 | 7.9 | 2.5× | 6.9 | 10.5 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 5.1 | 4.0 | 5.7 | 1.6× | 4.0 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.4 | 3.3 | 3.5 | — | 2.9 | 8.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.0 | 3.0 | 3.1 | — | 2.7 | 8.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 5.1 | 4.3 | 5.1 | — | 4.1 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 5.5 | 5.0 | 5.5 | — | 4.2 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 3.4 | 3.4 | 3.6 | — | 2.7 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.1 | 2.0 | 2.7 | — | 1.9 | 7.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 5.2 | 5.1 | 7.7 | — | 3.6 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 3.7 | 3.6 | 4.8 | — | 3.1 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 4.7 | 4.5 | 4.8 | — | 4.4 | 7.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 4.2 | 4.2 | 4.9 | 0.9× | 4.2 | 7.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 3.1 | 3.1 | 3.2 | 0.7× | 2.8 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 6.6 | 6.5 | 6.8 | 1.4× | 6.0 | 9.4 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 5.3 | 4.6 | 5.3 | — | 6.1 | 8.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 3.3 | 3.2 | 3.5 | 0.6× | 3.0 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 6.3 | 6.3 | 6.5 | 1.2× | 5.8 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 3.1 | 3.0 | 3.3 | — | 2.9 | 7.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 3.5 | 3.4 | 3.6 | 1.2× | 3.0 | 7.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 1.9 | 1.9 | 1.9 | 0.6× | 1.6 | 5.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 6.5 | 6.3 | 6.5 | — | 5.6 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 13.2 | 13.2 | 13.3 | — | 12.7 | 9.7 |
| rtk test | 7 | 118 | 125 | — | 14% | 17.5 | 15.0 | 18.5 | — | 16.0 | 13.0 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 15.1 | 14.2 | 15.9 | — | 16.0 | 11.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 25.7 | 25.5 | 26.0 | — | 24.9 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 9.8 | 9.2 | 10.1 | — | 9.1 | 9.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 14.4 | 14.1 | 14.6 | — | 25.5 | 10.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 11.1 | 10.9 | 11.6 | — | 21.9 | 10.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 24.3 | 23.4 | 25.4 | — | 40.1 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 64.8 | 63.8 | 65.6 | — | 62.0 | 21.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 39.7 | 39.2 | 46.6 | — | 40.7 | 15.5 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 13.3 | 12.0 | 13.3 | 1.2× | 30.5 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.2 | 4.2 | 4.2 | — | 3.8 | 8.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.1 | 4.1 | 4.2 | — | 3.8 | 9.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 5.5 | 5.3 | 5.8 | — | 4.5 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 5.6 | 5.4 | 6.1 | — | 4.9 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 4.3 | 3.7 | 4.4 | — | 3.4 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.2 | 2.1 | 2.2 | — | 1.8 | 7.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 4.4 | 4.0 | 4.5 | — | 3.2 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 4.2 | 3.5 | 4.3 | — | 3.2 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 66.6 | 66.0 | 67.5 | — | 70.3 | 35.9 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 66.7 | 66.3 | 67.2 | 1.0× | 70.3 | 35.8 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 65.1 | 64.9 | 66.1 | 1.0× | 68.3 | 35.8 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 71.3 | 71.0 | 71.5 | 1.1× | 72.9 | 35.9 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 69.5 | 69.2 | 69.5 | — | 77.1 | 35.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 66.7 | 66.4 | 66.8 | 1.0× | 69.9 | 35.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 72.0 | 71.8 | 72.2 | 1.0× | 74.1 | 35.8 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 3.9 | 3.8 | 4.0 | — | 4.5 | 7.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 3.8 | 3.8 | 4.1 | 1.0× | 4.4 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.6 | 2.6 | 2.6 | 0.7× | 2.5 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 8.5 | 7.5 | 8.6 | — | 7.5 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 19.5 | 19.4 | 19.6 | — | 18.3 | 9.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 21.2 | 20.5 | 23.3 | — | 21.9 | 16.2 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 28.0 | 27.8 | 30.6 | — | 33.0 | 16.7 |
| rtk summary | 7 | 127 | 134 | — | 57% | 223 | 219 | 226 | — | 222 | 15.9 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 13.0 | 13.0 | 13.0 | — | 12.5 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 122 | 130 | — | 100% | 282 | 279 | 283 | — | 283 | 31.9 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 282 | 278 | 282 | — | 281 | 31.7 |
| raw pytest | 4 | 407 | 411 | — | 100% | 278 | 275 | 279 | — | 277 | 31.9 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 125 | 131 | — | 100% | 21.0 | 19.8 | 21.0 | — | 27.1 | 17.1 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 27.9 | 26.3 | 28.4 | — | 32.6 | 17.2 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 17.7 | 17.5 | 17.7 | — | 24.0 | 17.4 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 94.9 | 86.6 | 98.2 | — | 108 | 49.4 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 88.5 | 82.5 | 89.2 | — | 102 | 49.0 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 686 | 667 | 693 | — | 1,485 | 249.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 681 | 669 | 682 | — | 1,471 | 246.9 |
| raw tsc | 5 | 77 | 82 | — | 100% | 672 | 662 | 676 | — | 1,465 | 247.1 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 155 | 151 | 159 | — | 207 | 84.6 |
| rtk lint eslint | 5 | 107 | 112 | — | 100% | 159 | 157 | 160 | — | 209 | 85.0 |
| raw eslint | 2 | 127 | 129 | — | 100% | 151 | 150 | 156 | — | 204 | 86.4 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 730 | 737 | — | 100% | 1,380 | 1,365 | 1,383 | — | 3,923 | 126.4 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,358 | 1,341 | 1,372 | — | 3,914 | 123.9 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,376 | 1,360 | 1,376 | — | 3,923 | 125.5 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | — | 100% | 795 | 737 | 812 | — | 1,916 | 133.3 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 814 | 731 | 821 | — | 1,904 | 136.7 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 812 | 728 | 814 | — | 1,902 | 133.3 |
| rtk jest | 3 | 1,507 | 1,510 | — | 100% | 726 | 661 | 730 | — | 1,810 | 134.2 |
| raw npm test | 2 | 752 | 754 | — | 100% | 797 | 717 | 802 | — | 1,902 | 133.9 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 507 | 467 | 579 | — | 676 | 222.1 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 701 | 675 | 717 | — | 1,074 | 225.4 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 650 | 582 | 662 | — | 1,012 | 224.2 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 328 | 318 | 330 | — | 598 | 221.0 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 350 | 344 | 351 | — | 652 | 220.0 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 550 | 528 | 550 | — | 857 | 222.3 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 518 | 491 | 529 | — | 860 | 221.9 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 2.7 | 7.1 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 321 | 305 | 323 | — | 560 | 221.1 |
| agent-browser (4 calls) | 32 | 153 | 185 | — | 100% | 504 | 470 | 507 | — | 850 | 221.0 |
| agent-browser batch (1 call) | 34 | 161 | 195 | — | 100% | 470 | 447 | 472 | — | 823 | 220.3 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 322 | 314 | 325 | — | 562 | 221.3 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 532 | 485 | 543 | — | 864 | 222.1 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 538 | 473 | 541 | — | 883 | 222.7 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 318 | 314 | 324 | — | 558 | 220.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 507 | 469 | 543 | — | 856 | 221.6 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 490 | 452 | 516 | — | 839 | 221.6 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.7 | 8.2 |
| console | 4.1 | 8.9 |
| screenshot #card | 32.7 | 33.5 |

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
