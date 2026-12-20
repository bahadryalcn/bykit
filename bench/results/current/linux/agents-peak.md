# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: 72bbac9; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.5 | 4.5 | 4.6 | — | 4.9 | 9.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.6 | 4.6 | 4.9 | — | 4.2 | 9.4 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 13.2 | 12.6 | 13.4 | 2.9× | 11.5 | 10.6 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 23.7 | 23.6 | 25.7 | — | 16.4 | 15.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 14.0 | 13.7 | 14.5 | 3.0× | 12.3 | 10.5 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 6.7 | 6.7 | 7.2 | 1.5× | 6.8 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.9 | 4.9 | 5.1 | — | 4.1 | 8.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 4.2 | 4.1 | 4.7 | — | 3.7 | 8.9 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.1 | 8.0 | 9.3 | — | 6.6 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.5 | 7.5 | 9.1 | — | 6.5 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 7.6 | 7.5 | 7.9 | — | 5.3 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.7 | 3.6 | 3.9 | — | 3.0 | 7.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 8.1 | 7.4 | 8.3 | — | 6.2 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.6 | 7.2 | 8.3 | — | 5.9 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 5.4 | 5.3 | 6.1 | — | 5.0 | 7.4 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 4.9 | 4.9 | 5.5 | 0.9× | 4.6 | 7.6 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 3.4 | 3.0 | 3.4 | 0.6× | 2.7 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 10.5 | 10.0 | 11.1 | 1.9× | 7.9 | 9.4 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 6.5 | 5.3 | 6.7 | — | 7.6 | 8.5 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 3.7 | 3.2 | 4.0 | 0.6× | 3.1 | 5.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 9.5 | 9.4 | 9.8 | 1.5× | 7.9 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.1 | 4.7 | 5.1 | — | 4.6 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.6 | 4.4 | 4.8 | 0.9× | 4.2 | 8.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.6 | 2.6 | 2.7 | 0.5× | 2.1 | 5.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 10.0 | 9.3 | 10.7 | — | 8.4 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 15.1 | 14.9 | 15.4 | — | 13.9 | 9.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 21.0 | 20.2 | 21.6 | — | 19.2 | 14.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 20.4 | 20.3 | 21.1 | — | 21.2 | 15.1 |
| rtk summary | 7 | 117 | 124 | — | 57% | 29.0 | 28.8 | 31.8 | — | 28.3 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 10.9 | 10.6 | 11.5 | — | 10.4 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 16.7 | 16.3 | 17.7 | — | 35.7 | 11.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 13.3 | 13.1 | 14.9 | — | 32.3 | 10.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 33.1 | 32.2 | 33.8 | — | 55.0 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 84.8 | 84.7 | 89.5 | — | 81.7 | 21.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 63.0 | 60.6 | 66.6 | — | 61.6 | 15.7 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 16.9 | 15.0 | 18.1 | 1.3× | 42.5 | 5.6 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 5.1 | 5.0 | 5.4 | — | 4.6 | 9.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.7 | 4.5 | 5.2 | — | 4.3 | 9.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.2 | 8.8 | 9.3 | — | 7.1 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 8.7 | 8.6 | 8.7 | — | 7.1 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 8.2 | 7.2 | 9.2 | — | 6.0 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.5 | 3.3 | 3.7 | — | 2.9 | 7.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 8.6 | 8.2 | 9.1 | — | 6.8 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.7 | 7.5 | 8.0 | — | 6.0 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 9.7 | 9.3 | 11.0 | — | 13.9 | 7.3 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 8.6 | 8.3 | 9.7 | 0.9× | 13.9 | 7.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 7.4 | 6.6 | 7.8 | 0.8× | 11.5 | 6.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 15.3 | 13.5 | 15.4 | 1.6× | 17.3 | 13.5 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 14.9 | 13.6 | 19.1 | — | 25.2 | 8.4 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 10.1 | 9.8 | 10.3 | 0.7× | 15.3 | 6.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 17.6 | 17.5 | 19.3 | 1.2× | 21.1 | 14.1 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.8 | 6.5 | 7.2 | — | 7.1 | 8.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 6.1 | 5.9 | 6.9 | 0.9× | 6.5 | 8.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.9 | 3.6 | 4.1 | 0.6× | 3.5 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 12.5 | 11.8 | 13.3 | — | 11.3 | 10.2 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 17.7 | 17.3 | 19.7 | — | 17.4 | 9.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 23.5 | 23.2 | 23.8 | — | 22.8 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 31.4 | 30.4 | 33.3 | — | 37.2 | 16.7 |
| rtk summary | 7 | 127 | 134 | — | 57% | 183 | 183 | 193 | — | 185 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 12.1 | 11.8 | 13.9 | — | 12.0 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 122 | 130 | — | 100% | 251 | 243 | 261 | — | 254 | 31.7 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 253 | 252 | 259 | — | 257 | 31.6 |
| raw pytest | 4 | 408 | 412 | — | 100% | 245 | 238 | 249 | — | 245 | 31.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 125 | 131 | — | 100% | 23.9 | 23.6 | 25.1 | — | 30.6 | 17.5 |
| rtk cargo test | 4 | 216 | 220 | — | 100% | 33.5 | 32.5 | 33.5 | — | 39.5 | 17.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 21.3 | 20.5 | 21.4 | — | 28.2 | 17.5 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 89.1 | 86.1 | 89.3 | — | 106 | 50.0 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 89.8 | 87.3 | 95.4 | — | 102 | 50.0 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 658 | 625 | 659 | — | 1,365 | 250.7 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 658 | 644 | 663 | — | 1,370 | 249.1 |
| raw tsc | 5 | 77 | 82 | — | 100% | 651 | 617 | 651 | — | 1,356 | 246.5 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 150 | 149 | 159 | — | 202 | 85.3 |
| rtk lint eslint | 5 | 107 | 112 | — | 100% | 159 | 152 | 168 | — | 207 | 88.1 |
| raw eslint | 2 | 130 | 132 | — | 100% | 151 | 141 | 151 | — | 195 | 86.0 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 732 | 739 | — | 100% | 1,384 | 1,368 | 1,419 | — | 3,976 | 125.4 |
| rtk vitest ¹ | 5 | 43 | 48 | — | 0% | 1,385 | 1,359 | 1,388 | — | 3,989 | 123.7 |
| raw vitest | 3 | 1,415 | 1,418 | — | 100% | 1,409 | 1,352 | 1,420 | — | 4,061 | 127.5 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | — | 100% | 788 | 712 | 811 | — | 1,886 | 134.6 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 790 | 710 | 797 | — | 1,879 | 136.1 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 781 | 775 | 821 | — | 1,871 | 133.5 |
| rtk jest | 3 | 1,507 | 1,510 | — | 100% | 715 | 673 | 738 | — | 1,791 | 135.2 |
| raw npm test | 2 | 752 | 754 | — | 100% | 800 | 687 | 815 | — | 1,893 | 133.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 134 | 176 | — | 4/4 PNGs | 679 | 550 | 681 | — | 904 | 222.1 |
| agent-browser (12 calls) ¹ | 113 | 148 | 261 | — | 4/4 PNGs | 770 | 750 | 783 | — | 1,275 | 224.4 |
| agent-browser batch (1 call) | 119 | 148 | 267 | — | 4/4 PNGs | 711 | 669 | 715 | — | 1,221 | 223.4 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 389 | 365 | 389 | — | 689 | 220.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 457 | 405 | 458 | — | 800 | 219.2 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 630 | 627 | 670 | — | 1,198 | 222.2 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 598 | 567 | 613 | — | 1,053 | 220.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 106 | 105 | 106 | — | 3.3 | 7.2 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 399 | 386 | 400 | — | 700 | 220.2 |
| agent-browser (4 calls) | 32 | 160 | 192 | — | 100% | 601 | 570 | 619 | — | 1,096 | 223.0 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 560 | 553 | 575 | — | 998 | 222.2 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 390 | 383 | 396 | — | 710 | 219.2 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 640 | 573 | 652 | — | 1,092 | 222.0 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 587 | 575 | 594 | — | 1,068 | 221.8 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 379 | 372 | 385 | — | 666 | 220.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 602 | 562 | 621 | — | 1,096 | 222.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 588 | 566 | 588 | — | 1,027 | 222.2 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 5.9 | 11.4 |
| console | 4.9 | 11.4 |
| screenshot #card | 33.1 | 50.1 |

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
