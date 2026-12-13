# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.23; commit: 24d7070; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 5.3 | 4.9 | 6.7 | — | 6.7 | 9.4 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 5.4 | 5.2 | 5.6 | — | 4.9 | 8.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 15.0 | 14.0 | 16.6 | 2.8× | 14.1 | 10.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 27.5 | 26.2 | 28.1 | — | 20.5 | 15.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 14.4 | 13.1 | 16.6 | 2.7× | 12.4 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 7.1 | 7.0 | 9.0 | 1.3× | 8.1 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 12.7 | 11.7 | 12.7 | — | 11.6 | 11.1 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 11.4 | 11.0 | 14.8 | — | 11.8 | 11.1 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.2 | 7.9 | 8.8 | — | 6.9 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.0 | 7.7 | 10.9 | — | 6.9 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 8.3 | 7.8 | 9.5 | — | 5.7 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.5 | 3.5 | 3.6 | — | 2.9 | 7.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.0 | 6.6 | 8.1 | — | 5.6 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 8.1 | 6.5 | 8.8 | — | 5.4 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 8.0 | 7.3 | 9.3 | — | 7.2 | 7.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 5.4 | 5.2 | 6.4 | 0.7× | 5.0 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 12.2 | 11.0 | 13.2 | 1.5× | 10.8 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 9.2 | 8.4 | 10.4 | — | 10.1 | 7.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 5.8 | 5.8 | 6.6 | 0.6× | 5.5 | 5.4 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 13.9 | 11.8 | 14.4 | 1.5× | 11.9 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.5 | 5.5 | 7.5 | — | 7.2 | 7.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.9 | 2.9 | 4.4 | 0.5× | 2.6 | 5.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 11.6 | 10.5 | 12.4 | — | 9.8 | 10.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 17.4 | 17.4 | 17.6 | — | 16.7 | 9.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 24.3 | 24.2 | 24.9 | — | 22.0 | 14.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 24.6 | 23.0 | 24.8 | — | 25.5 | 11.3 |
| rtk summary | 7 | 117 | 124 | — | 57% | 41.9 | 39.4 | 45.8 | — | 40.7 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 13.3 | 13.3 | 13.5 | — | 12.8 | 9.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 23.4 | 22.2 | 23.4 | — | 50.8 | 11.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 16.8 | 16.8 | 18.1 | — | 46.2 | 10.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 43.3 | 39.0 | 44.0 | — | 75.9 | 15.6 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 109 | 108 | 109 | — | 105 | 21.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 75.9 | 72.9 | 79.1 | — | 74.3 | 15.7 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 23.0 | 20.8 | 23.7 | 1.4× | 60.5 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 15.4 | 14.8 | 16.1 | — | 14.8 | 11.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 14.4 | 14.2 | 16.1 | — | 14.4 | 11.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.4 | 8.3 | 8.5 | — | 7.0 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 10.5 | 10.1 | 12.4 | — | 8.3 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.3 | 6.9 | 9.7 | — | 5.8 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.2 | 3.1 | 4.0 | — | 2.8 | 7.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 9.0 | 8.0 | 9.7 | — | 5.5 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.6 | 6.2 | 7.8 | — | 5.3 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 12.3 | 10.0 | 13.1 | — | 16.4 | 7.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 7.4 | 7.4 | 9.2 | 0.6× | 13.4 | 6.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 15.3 | 14.9 | 15.9 | 1.2× | 19.4 | 9.2 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 18.1 | 16.8 | 18.1 | — | 30.4 | 7.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 11.3 | 11.3 | 14.3 | 0.6× | 18.2 | 6.2 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 22.9 | 21.4 | 22.9 | 1.3× | 25.8 | 14.0 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 7.4 | 6.7 | 8.4 | — | 8.8 | 7.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.9 | 3.8 | 5.2 | 0.5× | 4.1 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 14.3 | 14.0 | 14.4 | — | 12.3 | 10.2 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 25.3 | 24.1 | 25.4 | — | 24.1 | 9.4 |
| rtk test | 7 | 127 | 134 | — | 14% | 34.4 | 33.8 | 38.4 | — | 35.1 | 16.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 43.6 | 41.1 | 47.1 | — | 52.3 | 16.5 |
| rtk summary | 7 | 127 | 134 | — | 57% | 316 | 314 | 318 | — | 314 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 17.4 | 17.0 | 17.5 | — | 16.7 | 9.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 124 | 132 | — | 100% | 437 | 435 | 442 | — | 442 | 31.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 437 | 432 | 447 | — | 440 | 31.7 |
| raw pytest | 4 | 407 | 411 | — | 100% | 429 | 427 | 430 | — | 430 | 31.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 34.3 | 33.5 | 34.6 | — | 47.6 | 17.7 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 48.9 | 45.9 | 49.7 | — | 62.6 | 17.5 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 30.0 | 30.0 | 30.3 | — | 45.5 | 17.7 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,043 | 1,028 | 1,043 | — | 2,061 | 243.9 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,034 | 1,026 | 1,035 | — | 2,047 | 246.9 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,017 | 1,011 | 1,023 | — | 2,031 | 245.4 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 224 | 221 | 227 | — | 288 | 86.2 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 229 | 226 | 233 | — | 292 | 85.9 |
| raw eslint | 2 | 127 | 129 | — | 100% | 221 | 215 | 226 | — | 284 | 86.8 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 734 | 741 | — | 100% | 2,011 | 1,996 | 2,013 | — | 5,751 | 127.6 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 2,005 | 1,993 | 2,007 | — | 5,763 | 123.9 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 2,008 | 1,985 | 2,021 | — | 5,770 | 125.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 1,167 | 1,097 | 1,169 | — | 2,852 | 135.1 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,128 | 1,090 | 1,135 | — | 2,783 | 135.5 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 1,169 | 1,161 | 1,173 | — | 2,811 | 133.8 |
| rtk jest | 3 | 1,505 | 1,508 | — | 100% | 1,051 | 986 | 1,058 | — | 2,680 | 135.2 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,085 | 1,074 | 1,123 | — | 2,796 | 135.3 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 656 | 635 | 782 | — | 1,126 | 232.7 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 932 | 915 | 940 | — | 1,717 | 234.9 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 864 | 858 | 864 | — | 1,636 | 234.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 502 | 488 | 510 | — | 953 | 230.3 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 564 | 509 | 564 | — | 1,048 | 229.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 732 | 720 | 735 | — | 1,399 | 233.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 692 | 675 | 703 | — | 1,328 | 231.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 106 | 106 | 106 | — | 3.3 | 7.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 482 | 476 | 492 | — | 928 | 229.9 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 700 | 668 | 705 | — | 1,336 | 231.7 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 693 | 676 | 699 | — | 1,348 | 232.8 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 515 | 499 | 522 | — | 960 | 231.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 716 | 698 | 720 | — | 1,403 | 233.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 700 | 681 | 701 | — | 1,330 | 232.6 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 498 | 484 | 504 | — | 940 | 230.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 722 | 690 | 729 | — | 1,417 | 232.8 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 726 | 690 | 732 | — | 1,384 | 233.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 6.1 | 12.9 |
| console | 4.5 | 14.0 |
| screenshot #card | 33.1 | 50.3 |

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
