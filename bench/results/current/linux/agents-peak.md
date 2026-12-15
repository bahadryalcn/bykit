# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.28; commit: 9d40e5b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 5.5 | 5.5 | 5.9 | — | 6.3 | 10.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 5.7 | 5.7 | 5.8 | — | 5.2 | 9.5 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 16.4 | 15.0 | 19.2 | 2.9× | 15.7 | 10.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 27.2 | 26.3 | 30.7 | — | 21.6 | 14.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 15.9 | 15.0 | 18.4 | 2.8× | 15.1 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 8.1 | 7.3 | 8.4 | 1.4× | 8.9 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 5.7 | 5.5 | 6.7 | — | 4.8 | 8.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 5.0 | 4.7 | 5.8 | — | 4.4 | 9.2 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 9.5 | 8.8 | 9.9 | — | 7.8 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 9.4 | 8.1 | 10.8 | — | 7.7 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 7.6 | 6.6 | 11.3 | — | 6.1 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.6 | 3.5 | 4.2 | — | 3.1 | 7.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 8.4 | 7.1 | 10.6 | — | 6.5 | 9.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.0 | 6.9 | 8.1 | — | 5.9 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 9.8 | 7.7 | 10.1 | — | 7.9 | 7.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 6.0 | 5.9 | 7.0 | 0.6× | 5.6 | 5.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 12.6 | 12.0 | 14.5 | 1.3× | 11.8 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 10.7 | 8.9 | 11.5 | — | 11.4 | 7.7 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 6.4 | 6.4 | 7.9 | 0.6× | 6.4 | 5.5 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 12.2 | 11.8 | 14.4 | 1.1× | 11.4 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.8 | 5.8 | 6.8 | — | 7.8 | 7.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.4 | 3.3 | 3.6 | 0.5× | 2.9 | 5.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 12.4 | 12.0 | 12.8 | — | 10.8 | 10.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 20.4 | 20.3 | 20.5 | — | 19.3 | 9.5 |
| rtk test | 7 | 118 | 125 | — | 14% | 27.1 | 26.3 | 27.1 | — | 25.0 | 14.7 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 30.9 | 28.2 | 31.0 | — | 29.6 | 11.5 |
| rtk summary | 7 | 117 | 124 | — | 57% | 41.9 | 41.6 | 49.3 | — | 42.9 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 15.3 | 14.7 | 15.4 | — | 14.5 | 9.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 23.6 | 23.0 | 24.2 | — | 50.9 | 11.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 18.5 | 17.2 | 19.2 | — | 45.8 | 10.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 44.6 | 42.2 | 46.7 | — | 79.3 | 15.6 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 124 | 121 | 126 | — | 122 | 21.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 87.9 | 87.8 | 93.9 | — | 87.2 | 15.7 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 23.5 | 22.9 | 23.8 | 1.3× | 64.1 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 7.4 | 6.9 | 7.9 | — | 6.7 | 9.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 6.9 | 6.7 | 7.1 | — | 6.3 | 9.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 10.3 | 8.8 | 10.9 | — | 8.1 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 11.6 | 10.2 | 13.2 | — | 9.4 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.4 | 7.3 | 10.9 | — | 7.0 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.5 | 3.4 | 3.5 | — | 2.9 | 7.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.4 | 7.4 | 7.7 | — | 6.0 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.9 | 7.3 | 7.9 | — | 5.7 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 12.4 | 10.8 | 13.2 | — | 18.3 | 7.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 8.7 | 8.3 | 10.1 | 0.7× | 15.4 | 6.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 18.1 | 17.6 | 19.5 | 1.5× | 22.8 | 9.4 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 19.7 | 19.3 | 21.0 | — | 34.4 | 7.7 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 13.8 | 13.7 | 16.4 | 0.7× | 20.4 | 6.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 23.2 | 22.1 | 23.8 | 1.2× | 27.7 | 12.3 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 7.3 | 7.0 | 8.9 | — | 9.7 | 7.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 5.1 | 4.3 | 6.4 | 0.7× | 4.4 | 6.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 14.1 | 13.9 | 16.5 | — | 13.6 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 28.4 | 27.4 | 29.2 | — | 27.3 | 9.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 37.4 | 36.9 | 37.9 | — | 37.7 | 16.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 50.3 | 47.4 | 50.4 | — | 57.3 | 16.7 |
| rtk summary | 7 | 127 | 134 | — | 57% | 312 | 307 | 313 | — | 310 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 19.4 | 19.4 | 20.1 | — | 18.9 | 9.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 125 | 133 | — | 100% | 425 | 421 | 429 | — | 429 | 31.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 421 | 417 | 430 | — | 430 | 31.6 |
| raw pytest | 4 | 407 | 411 | — | 100% | 419 | 411 | 423 | — | 421 | 31.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 36.4 | 35.1 | 36.4 | — | 47.6 | 17.5 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 49.8 | 48.9 | 50.8 | — | 62.5 | 17.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 31.6 | 30.6 | 31.6 | — | 45.1 | 17.6 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,022 | 1,000 | 1,027 | — | 2,060 | 248.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,016 | 1,006 | 1,037 | — | 2,061 | 246.7 |
| raw tsc | 5 | 77 | 82 | — | 100% | 996 | 985 | 1,002 | — | 2,019 | 250.1 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 231 | 227 | 231 | — | 300 | 86.5 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 236 | 233 | 238 | — | 300 | 85.8 |
| raw eslint | 2 | 127 | 129 | — | 100% | 226 | 221 | 227 | — | 294 | 86.6 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 733 | 740 | — | 100% | 2,027 | 1,997 | 2,033 | — | 5,813 | 125.8 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 2,026 | 1,971 | 2,049 | — | 5,808 | 122.4 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 2,020 | 2,009 | 2,022 | — | 5,812 | 124.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 164 | 170 | — | 100% | 1,158 | 1,108 | 1,168 | — | 2,811 | 137.3 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,094 | 1,086 | 1,177 | — | 2,800 | 134.6 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 1,105 | 1,084 | 1,144 | — | 2,793 | 135.9 |
| rtk jest | 3 | 1,506 | 1,509 | — | 100% | 987 | 980 | 1,001 | — | 2,643 | 134.1 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,118 | 1,083 | 1,137 | — | 2,762 | 136.1 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 687 | 654 | 792 | — | 1,169 | 232.9 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 944 | 922 | 945 | — | 1,762 | 234.5 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 875 | 860 | 878 | — | 1,678 | 235.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 521 | 506 | 527 | — | 986 | 230.0 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 564 | 554 | 574 | — | 1,078 | 229.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 736 | 718 | 745 | — | 1,443 | 231.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 703 | 700 | 729 | — | 1,382 | 232.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 106 | 106 | 107 | — | 3.9 | 7.2 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 502 | 494 | 506 | — | 982 | 230.4 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 723 | 717 | 730 | — | 1,427 | 231.6 |
| agent-browser batch (1 call) | 34 | 155 | 189 | — | 100% | 702 | 696 | 711 | — | 1,377 | 232.1 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 510 | 506 | 513 | — | 974 | 230.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 744 | 713 | 757 | — | 1,442 | 232.1 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 721 | 698 | 740 | — | 1,425 | 233.0 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 507 | 498 | 511 | — | 994 | 230.2 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 756 | 700 | 766 | — | 1,470 | 233.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 712 | 698 | 717 | — | 1,403 | 233.3 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 6.3 | 14.0 |
| console | 5.0 | 14.5 |
| screenshot #card | 33.0 | 50.5 |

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
