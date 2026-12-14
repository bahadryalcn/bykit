# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.26; commit: 27f2f89; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.7 | 4.6 | 4.7 | — | 5.3 | 9.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.6 | 4.6 | 5.1 | — | 4.1 | 9.5 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 14.0 | 13.7 | 14.6 | 3.0× | 11.8 | 10.5 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 29.3 | 28.6 | 29.8 | — | 18.1 | 15.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 12.4 | 11.8 | 13.5 | 2.7× | 9.8 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 7.7 | 7.2 | 9.4 | 1.7× | 6.7 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 11.4 | 10.7 | 11.7 | — | 10.5 | 11.0 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.7 | 10.4 | 11.8 | — | 10.2 | 11.2 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.3 | 8.2 | 9.7 | — | 6.2 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.6 | 7.8 | 9.1 | — | 5.5 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.1 | 6.0 | 7.4 | — | 4.5 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.8 | 2.7 | 4.6 | — | 2.2 | 7.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 8.4 | 8.0 | 10.3 | — | 5.1 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.4 | 6.1 | 7.6 | — | 3.9 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 6.7 | 6.2 | 7.4 | — | 5.6 | 7.5 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 4.2 | 4.1 | 5.9 | 0.6× | 4.1 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 11.1 | 9.9 | 12.1 | 1.7× | 8.7 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 7.8 | 7.5 | 9.6 | — | 8.2 | 7.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 4.7 | 4.6 | 4.7 | 0.6× | 3.9 | 5.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 12.8 | 10.6 | 14.4 | 1.6× | 9.0 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.2 | 5.3 | 6.3 | — | 6.1 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.7 | 2.6 | 3.5 | 0.4× | 2.1 | 5.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 10.3 | 9.7 | 10.7 | — | 8.1 | 10.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 17.6 | 17.1 | 17.6 | — | 16.1 | 9.7 |
| rtk test | 7 | 118 | 125 | — | 14% | 25.5 | 24.0 | 26.5 | — | 21.8 | 14.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 25.2 | 24.9 | 29.6 | — | 23.2 | 11.3 |
| rtk summary | 7 | 117 | 124 | — | 57% | 41.2 | 37.0 | 43.0 | — | 37.1 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 13.5 | 13.3 | 13.5 | — | 12.6 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 19.8 | 19.4 | 20.2 | — | 39.3 | 11.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 13.9 | 13.8 | 15.1 | — | 33.6 | 10.7 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 38.2 | 34.9 | 38.9 | — | 55.9 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 94.0 | 90.4 | 96.4 | — | 86.9 | 21.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 54.2 | 53.4 | 57.7 | — | 51.1 | 15.7 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 17.4 | 16.4 | 17.6 | 1.3× | 42.5 | 5.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 14.1 | 13.0 | 15.1 | — | 13.1 | 11.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 13.0 | 12.6 | 14.0 | — | 12.5 | 11.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.8 | 9.1 | 10.3 | — | 7.4 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 10.1 | 10.1 | 11.6 | — | 7.9 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 9.3 | 8.3 | 10.9 | — | 5.0 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.0 | 3.0 | 3.1 | — | 2.3 | 8.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 8.9 | 8.2 | 10.4 | — | 5.6 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.3 | 7.0 | 7.4 | — | 4.8 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 9.1 | 8.6 | 10.5 | — | 12.3 | 7.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 6.6 | 6.6 | 7.8 | 0.7× | 10.4 | 5.9 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 14.7 | 14.6 | 17.1 | 1.6× | 15.5 | 9.4 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 12.7 | 12.3 | 13.2 | — | 22.7 | 7.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 9.7 | 9.5 | 12.0 | 0.8× | 13.3 | 6.2 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 19.2 | 19.1 | 20.5 | 1.5× | 19.3 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 7.1 | 5.3 | 7.9 | — | 7.8 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.6 | 3.5 | 4.8 | 0.5× | 3.6 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 13.6 | 13.0 | 15.0 | — | 11.3 | 10.2 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 24.0 | 23.4 | 24.3 | — | 22.9 | 9.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 34.8 | 33.3 | 35.3 | — | 32.8 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 39.1 | 38.7 | 41.4 | — | 46.0 | 16.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 292 | 281 | 334 | — | 284 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 16.8 | 16.8 | 18.3 | — | 16.3 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 382 | 379 | 386 | — | 384 | 31.8 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 388 | 382 | 389 | — | 387 | 31.7 |
| raw pytest | 4 | 407 | 411 | — | 100% | 383 | 370 | 385 | — | 378 | 31.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 29.2 | 29.1 | 30.4 | — | 37.7 | 17.6 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 42.1 | 40.9 | 43.6 | — | 49.7 | 17.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 26.3 | 25.9 | 26.6 | — | 36.0 | 17.6 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 906 | 892 | 911 | — | 1,967 | 248.5 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 908 | 904 | 914 | — | 1,962 | 248.8 |
| raw tsc | 5 | 77 | 82 | — | 100% | 903 | 885 | 917 | — | 1,950 | 247.4 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 211 | 204 | 212 | — | 285 | 85.9 |
| rtk lint eslint | 5 | 107 | 112 | — | 100% | 216 | 212 | 217 | — | 278 | 84.6 |
| raw eslint | 2 | 127 | 129 | — | 100% | 213 | 202 | 214 | — | 276 | 90.6 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 731 | 738 | — | 100% | 1,886 | 1,835 | 1,890 | — | 5,461 | 127.5 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,869 | 1,852 | 1,908 | — | 5,362 | 122.8 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 1,872 | 1,821 | 1,873 | — | 5,376 | 125.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 164 | 170 | — | 100% | 1,001 | 995 | 1,009 | — | 2,585 | 135.2 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 995 | 986 | 997 | — | 2,555 | 134.2 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 998 | 995 | 1,018 | — | 2,559 | 133.4 |
| rtk jest | 3 | 1,506 | 1,509 | — | 100% | 908 | 901 | 915 | — | 2,444 | 135.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 978 | 975 | 985 | — | 2,546 | 135.4 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 633 | 615 | 638 | — | 1,070 | 225.1 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 900 | 881 | 914 | — | 1,610 | 228.7 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 851 | 829 | 866 | — | 1,553 | 228.2 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 490 | 472 | 490 | — | 910 | 224.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 538 | 536 | 539 | — | 981 | 222.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 739 | 699 | 741 | — | 1,388 | 227.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 665 | 649 | 676 | — | 1,235 | 226.2 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 106 | 105 | 106 | — | 3.1 | 7.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 459 | 453 | 471 | — | 888 | 224.1 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 676 | 654 | 679 | — | 1,248 | 226.1 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 676 | 655 | 681 | — | 1,278 | 225.3 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 478 | 473 | 483 | — | 944 | 224.2 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 707 | 688 | 711 | — | 1,313 | 225.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 691 | 660 | 704 | — | 1,308 | 226.5 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 483 | 469 | 485 | — | 906 | 224.6 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 708 | 687 | 713 | — | 1,329 | 225.9 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 699 | 683 | 701 | — | 1,297 | 225.3 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 5.6 | 12.3 |
| console | 4.3 | 12.2 |
| screenshot #card | 32.9 | 50.6 |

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
