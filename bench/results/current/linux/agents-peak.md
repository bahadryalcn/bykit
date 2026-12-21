# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: e0a11dc; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.4 | 4.4 | 5.8 | — | 4.5 | 9.7 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.1 | 3.9 | 4.2 | — | 3.5 | 9.5 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 14.1 | 13.8 | 16.0 | 3.4× | 11.9 | 10.5 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 27.8 | 26.8 | 29.9 | — | 18.0 | 15.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 12.7 | 12.3 | 12.9 | 3.1× | 10.0 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 6.9 | 6.5 | 7.9 | 1.7× | 6.5 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.0 | 3.9 | 4.0 | — | 3.4 | 9.1 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 4.0 | 3.9 | 4.4 | — | 3.6 | 9.1 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.0 | 7.3 | 8.7 | — | 5.9 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.2 | 6.6 | 10.0 | — | 5.4 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 8.1 | 6.8 | 8.4 | — | 4.3 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.8 | 2.7 | 4.6 | — | 2.4 | 7.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.1 | 5.9 | 8.2 | — | 4.4 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.1 | 5.2 | 8.0 | — | 4.5 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 6.2 | 5.6 | 6.9 | — | 5.7 | 7.7 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 5.5 | 5.5 | 6.5 | 0.9× | 5.3 | 7.8 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 4.1 | 4.0 | 6.3 | 0.7× | 3.5 | 5.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 9.7 | 9.6 | 9.7 | 1.6× | 8.1 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 7.0 | 6.0 | 7.3 | — | 7.9 | 8.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 4.3 | 4.2 | 5.7 | 0.6× | 4.1 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 10.3 | 10.1 | 12.2 | 1.5× | 8.6 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 4.9 | 4.7 | 5.7 | — | 4.3 | 8.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.2 | 4.1 | 4.5 | 0.9× | 3.8 | 8.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.5 | 2.4 | 2.6 | 0.5× | 2.0 | 5.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 9.8 | 9.7 | 9.9 | — | 8.0 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 18.3 | 18.2 | 19.3 | — | 17.2 | 10.0 |
| rtk test | 7 | 118 | 125 | — | 14% | 22.8 | 22.2 | 23.1 | — | 20.0 | 14.7 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 23.9 | 22.2 | 26.7 | — | 23.3 | 11.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 36.1 | 35.5 | 42.1 | — | 35.7 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 13.3 | 12.9 | 16.6 | — | 12.4 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 20.0 | 18.8 | 21.0 | — | 35.2 | 11.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 13.8 | 13.6 | 14.4 | — | 28.8 | 10.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 36.0 | 34.9 | 39.6 | — | 57.1 | 15.7 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 90.9 | 88.6 | 96.3 | — | 85.2 | 21.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 57.7 | 52.8 | 58.5 | — | 54.2 | 15.7 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 17.8 | 17.4 | 17.9 | 1.3× | 42.7 | 5.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 5.8 | 5.5 | 6.1 | — | 5.2 | 9.6 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 6.8 | 5.3 | 8.4 | — | 5.5 | 9.4 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.7 | 8.1 | 8.9 | — | 6.7 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.7 | 8.5 | 10.6 | — | 7.3 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.0 | 6.0 | 7.2 | — | 4.3 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.9 | 2.8 | 2.9 | — | 2.3 | 7.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.4 | 7.1 | 10.4 | — | 5.3 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.2 | 6.1 | 7.0 | — | 4.7 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 7.4 | 7.1 | 7.6 | — | 10.4 | 7.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 7.1 | 7.1 | 7.7 | 1.0× | 10.2 | 7.8 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 5.7 | 5.6 | 5.8 | 0.8× | 8.8 | 5.9 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 13.4 | 13.4 | 15.3 | 1.8× | 13.9 | 9.4 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 11.5 | 11.2 | 12.0 | — | 20.5 | 8.3 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 8.7 | 8.6 | 8.9 | 0.8× | 11.3 | 6.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 17.2 | 17.1 | 18.6 | 1.5× | 18.0 | 9.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.1 | 5.0 | 5.4 | — | 5.6 | 8.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 5.2 | 4.9 | 5.4 | 1.0× | 5.6 | 8.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.2 | 3.2 | 3.3 | 0.6× | 3.0 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 14.2 | 13.5 | 17.3 | — | 11.1 | 10.3 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 141 | 149 | — | 100% | 24.5 | 24.4 | 24.7 | — | 23.4 | 10.0 |
| rtk test | 7 | 127 | 134 | — | 14% | 34.2 | 30.3 | 34.3 | — | 31.5 | 16.4 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 44.7 | 39.5 | 45.4 | — | 47.1 | 16.7 |
| rtk summary | 7 | 127 | 134 | — | 57% | 272 | 271 | 273 | — | 271 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 17.3 | 16.9 | 17.3 | — | 16.4 | 9.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 121 | 129 | — | 100% | 370 | 364 | 372 | — | 369 | 31.7 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 373 | 367 | 377 | — | 372 | 31.6 |
| raw pytest | 4 | 407 | 411 | — | 100% | 366 | 360 | 367 | — | 364 | 31.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 125 | 131 | — | 100% | 29.1 | 27.9 | 29.2 | — | 37.0 | 17.5 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 40.7 | 39.8 | 41.5 | — | 47.7 | 17.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 25.7 | 25.5 | 26.3 | — | 34.8 | 17.6 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 116 | 112 | 120 | — | 136 | 49.7 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 121 | 109 | 126 | — | 137 | 49.8 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 922 | 912 | 925 | — | 1,962 | 248.1 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 921 | 908 | 924 | — | 1,948 | 246.0 |
| raw tsc | 5 | 77 | 82 | — | 100% | 911 | 908 | 911 | — | 1,946 | 249.4 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 208 | 205 | 209 | — | 274 | 84.5 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 209 | 207 | 210 | — | 274 | 85.1 |
| raw eslint | 2 | 127 | 129 | — | 100% | 201 | 193 | 201 | — | 265 | 87.1 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 729 | 736 | — | 100% | 1,857 | 1,842 | 1,863 | — | 5,330 | 126.5 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,848 | 1,839 | 1,850 | — | 5,285 | 125.3 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 1,844 | 1,824 | 1,846 | — | 5,287 | 126.3 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | — | 100% | 1,002 | 974 | 1,005 | — | 2,535 | 137.2 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 987 | 979 | 995 | — | 2,501 | 133.6 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 979 | 970 | 985 | — | 2,535 | 133.0 |
| rtk jest | 3 | 1,506 | 1,509 | — | 100% | 889 | 876 | 942 | — | 2,407 | 134.7 |
| raw npm test | 2 | 752 | 754 | — | 100% | 971 | 956 | 972 | — | 2,514 | 135.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 677 | 626 | 726 | — | 1,014 | 222.0 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 870 | 849 | 884 | — | 1,557 | 224.3 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 835 | 798 | 848 | — | 1,495 | 224.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 458 | 444 | 460 | — | 836 | 220.0 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 504 | 472 | 515 | — | 932 | 220.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 718 | 652 | 725 | — | 1,313 | 222.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 679 | 638 | 679 | — | 1,247 | 222.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 106 | 106 | 106 | — | 3.4 | 11.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 455 | 447 | 461 | — | 836 | 220.0 |
| agent-browser (4 calls) | 32 | 156 | 188 | — | 100% | 678 | 649 | 682 | — | 1,255 | 223.2 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 657 | 643 | 682 | — | 1,226 | 223.2 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 453 | 441 | 459 | — | 840 | 221.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 692 | 648 | 696 | — | 1,297 | 222.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 678 | 646 | 680 | — | 1,250 | 223.1 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 452 | 439 | 460 | — | 850 | 220.1 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 686 | 668 | 718 | — | 1,319 | 222.9 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 658 | 635 | 658 | — | 1,204 | 221.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.6 | 10.1 |
| console | 3.6 | 10.5 |
| screenshot #card | 33.3 | 50.8 |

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
