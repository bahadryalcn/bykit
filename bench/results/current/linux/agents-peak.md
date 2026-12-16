# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.29; commit: 773de2b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.5 | 4.5 | 4.6 | — | 4.9 | 9.5 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.7 | 4.6 | 5.7 | — | 4.4 | 9.2 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 14.5 | 12.7 | 15.1 | 3.1× | 11.7 | 10.5 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 24.5 | 23.9 | 30.5 | — | 17.7 | 15.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 13.8 | 13.1 | 14.5 | 2.9× | 12.4 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 7.5 | 6.8 | 8.2 | 1.6× | 7.3 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.0 | 3.9 | 4.4 | — | 3.6 | 8.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.8 | 3.6 | 4.7 | — | 3.5 | 9.0 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.6 | 6.5 | 8.5 | — | 5.6 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.0 | 6.7 | 9.0 | — | 5.7 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.1 | 5.9 | 6.4 | — | 4.7 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.4 | 2.8 | 3.8 | — | 2.5 | 7.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.4 | 6.2 | 6.4 | — | 4.9 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 5.8 | 5.8 | 6.5 | — | 4.4 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 7.6 | 7.2 | 7.7 | — | 6.9 | 7.3 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 6.9 | 6.5 | 7.2 | 0.9× | 6.3 | 7.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 5.2 | 4.8 | 11.8 | 0.7× | 4.4 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 10.4 | 10.0 | 10.8 | 1.4× | 9.1 | 9.4 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 7.7 | 7.1 | 8.8 | — | 9.1 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 5.4 | 5.1 | 6.2 | 0.7× | 5.0 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 12.6 | 12.5 | 13.6 | 1.6× | 9.9 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.0 | 4.9 | 5.1 | — | 4.6 | 8.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.6 | 4.2 | 5.7 | 0.9× | 4.4 | 8.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.7 | 2.6 | 2.7 | 0.5× | 2.2 | 5.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 10.2 | 10.0 | 10.7 | — | 8.8 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 16.1 | 15.7 | 59.6 | — | 15.2 | 9.3 |
| rtk test | 7 | 118 | 125 | — | 14% | 21.1 | 21.0 | 24.6 | — | 20.3 | 14.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 22.3 | 20.8 | 24.2 | — | 22.4 | 11.9 |
| rtk summary | 7 | 117 | 124 | — | 57% | 33.4 | 33.3 | 128 | — | 34.0 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 12.9 | 12.6 | 59.7 | — | 12.0 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 19.4 | 19.2 | 19.6 | — | 39.5 | 11.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 13.9 | 13.6 | 14.0 | — | 35.3 | 9.8 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 35.6 | 34.8 | 37.5 | — | 62.2 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 98.3 | 97.5 | 102 | — | 95.5 | 21.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 71.6 | 70.9 | 73.4 | — | 69.7 | 15.7 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 18.0 | 17.5 | 18.2 | 1.3× | 48.1 | 5.6 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 5.7 | 5.5 | 5.7 | — | 5.1 | 8.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 5.2 | 5.1 | 5.3 | — | 4.7 | 8.9 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 10.1 | 9.0 | 11.2 | — | 7.2 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 8.8 | 8.8 | 15.2 | — | 7.4 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.7 | 6.9 | 8.0 | — | 5.7 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.9 | 2.8 | 2.9 | — | 2.3 | 7.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.1 | 6.0 | 7.2 | — | 4.8 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 5.8 | 5.6 | 8.5 | — | 4.8 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 9.0 | 8.8 | 10.5 | — | 14.9 | 7.2 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 8.8 | 8.8 | 9.0 | 1.0× | 13.7 | 7.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 6.7 | 6.2 | 6.8 | 0.7× | 10.9 | 5.9 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 14.9 | 14.2 | 18.5 | 1.6× | 18.1 | 9.4 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 15.1 | 13.7 | 17.2 | — | 26.0 | 8.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 10.3 | 10.1 | 12.3 | 0.7× | 15.2 | 6.0 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 38.0 | 20.4 | 70.5 | 2.5× | 22.0 | 14.3 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.6 | 5.5 | 5.8 | — | 6.0 | 8.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 5.0 | 5.0 | 5.6 | 0.9× | 5.6 | 8.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.3 | 3.3 | 3.5 | 0.6× | 3.2 | 6.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 13.2 | 12.1 | 97.3 | — | 11.6 | 10.3 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 141 | 149 | — | 100% | 21.6 | 21.5 | 22.8 | — | 21.0 | 9.5 |
| rtk test | 7 | 127 | 134 | — | 14% | 28.7 | 26.5 | 31.1 | — | 27.3 | 16.2 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 37.7 | 37.3 | 39.4 | — | 45.0 | 16.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 242 | 242 | 273 | — | 242 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.4 | 15.2 | 16.1 | — | 15.0 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 326 | 320 | 328 | — | 327 | 31.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 336 | 328 | 337 | — | 333 | 31.6 |
| raw pytest | 4 | 407 | 411 | — | 100% | 328 | 323 | 336 | — | 330 | 31.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 28.7 | 28.5 | 28.7 | — | 37.9 | 17.5 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 41.3 | 39.3 | 43.7 | — | 49.9 | 17.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 24.9 | 24.5 | 25.1 | — | 35.6 | 17.6 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 796 | 787 | 805 | — | 1,612 | 244.9 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 824 | 797 | 842 | — | 1,610 | 244.6 |
| raw tsc | 5 | 77 | 82 | — | 100% | 786 | 779 | 820 | — | 1,589 | 246.8 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 176 | 175 | 177 | — | 226 | 84.9 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 186 | 184 | 191 | — | 234 | 84.6 |
| raw eslint | 2 | 127 | 129 | — | 100% | 176 | 169 | 178 | — | 226 | 84.6 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 729 | 736 | — | 100% | 1,601 | 1,571 | 1,609 | — | 4,575 | 125.4 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,632 | 1,607 | 1,657 | — | 4,579 | 121.7 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,598 | 1,577 | 1,607 | — | 4,586 | 124.9 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 162 | 168 | — | 100% | 904 | 891 | 907 | — | 2,226 | 133.5 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 906 | 856 | 935 | — | 2,210 | 135.5 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 905 | 890 | 969 | — | 2,208 | 135.3 |
| rtk jest | 3 | 1,504 | 1,507 | — | 100% | 852 | 824 | 859 | — | 2,100 | 134.5 |
| raw npm test | 2 | 752 | 754 | — | 100% | 891 | 879 | 893 | — | 2,179 | 135.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 650 | 562 | 729 | — | 958 | 225.9 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 870 | 841 | 883 | — | 1,456 | 228.4 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 778 | 765 | 779 | — | 1,362 | 228.1 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 443 | 419 | 448 | — | 764 | 223.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 489 | 424 | 495 | — | 857 | 222.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 671 | 631 | 675 | — | 1,232 | 225.9 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 632 | 605 | 647 | — | 1,160 | 225.3 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 3.2 | 7.1 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 426 | 404 | 441 | — | 728 | 222.3 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 625 | 620 | 668 | — | 1,187 | 226.5 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 817 | 595 | 878 | — | 1,113 | 226.1 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 498 | 465 | 529 | — | 740 | 222.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 831 | 671 | 914 | — | 1,205 | 226.3 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 636 | 589 | 646 | — | 1,168 | 225.4 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 429 | 391 | 438 | — | 734 | 223.1 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 683 | 616 | 747 | — | 1,229 | 226.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 679 | 646 | 725 | — | 1,190 | 225.4 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 5.8 | 11.2 |
| console | 4.1 | 9.6 |
| screenshot #card | 34.0 | 50.7 |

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
