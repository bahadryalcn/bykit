# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.24; commit: 7d43b0f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.5 | 4.4 | 4.6 | — | 5.4 | 9.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.7 | 4.6 | 5.2 | — | 4.3 | 8.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 12.1 | 11.7 | 16.0 | 2.6× | 11.4 | 10.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 23.3 | 23.1 | 24.0 | — | 17.8 | 14.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 14.2 | 13.2 | 16.3 | 3.0× | 11.8 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 7.8 | 6.8 | 8.0 | 1.7× | 7.0 | 5.4 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 10.3 | 9.9 | 10.4 | — | 9.5 | 11.1 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 9.2 | 9.2 | 9.6 | — | 8.8 | 11.3 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.0 | 7.0 | 7.6 | — | 5.7 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 9.7 | 7.8 | 9.8 | — | 5.5 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 5.7 | 5.6 | 6.2 | — | 4.4 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.7 | 2.7 | 2.8 | — | 2.2 | 7.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.8 | 6.1 | 7.5 | — | 4.8 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 5.8 | 5.5 | 6.0 | — | 4.3 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 7.6 | 7.1 | 7.8 | — | 6.2 | 7.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 4.7 | 4.6 | 5.2 | 0.6× | 4.3 | 5.4 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 10.1 | 9.8 | 11.0 | 1.3× | 8.6 | 9.4 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 7.7 | 7.0 | 8.6 | — | 8.7 | 7.7 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 5.1 | 5.0 | 6.0 | 0.7× | 4.9 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 10.3 | 9.5 | 12.2 | 1.3× | 9.3 | 9.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.8 | 5.0 | 6.9 | — | 5.8 | 7.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.6 | 2.5 | 2.8 | 0.5× | 2.2 | 5.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 9.6 | 9.6 | 9.7 | — | 8.3 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 15.6 | 15.5 | 15.6 | — | 14.6 | 9.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 21.2 | 20.6 | 23.2 | — | 20.0 | 14.7 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 21.7 | 21.0 | 22.2 | — | 22.1 | 11.5 |
| rtk summary | 7 | 117 | 124 | — | 57% | 32.1 | 31.8 | 35.0 | — | 31.5 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.8 | 11.6 | 11.8 | — | 11.2 | 9.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 20.5 | 19.7 | 20.6 | — | 44.4 | 11.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 15.1 | 14.8 | 16.9 | — | 40.4 | 10.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 37.7 | 34.7 | 39.6 | — | 63.5 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 99.4 | 98.3 | 100 | — | 96.0 | 21.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 71.2 | 70.6 | 71.2 | — | 69.5 | 15.7 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 18.6 | 17.6 | 19.6 | 1.2× | 49.1 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 12.3 | 12.1 | 12.4 | — | 11.7 | 11.6 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.9 | 11.7 | 12.6 | — | 11.5 | 11.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.0 | 7.9 | 8.3 | — | 6.6 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.3 | 8.9 | 9.7 | — | 7.4 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.6 | 7.4 | 7.7 | — | 5.9 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.9 | 2.8 | 2.9 | — | 2.3 | 7.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.4 | 6.3 | 6.9 | — | 4.8 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.1 | 5.5 | 6.7 | — | 4.7 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 9.9 | 9.3 | 11.0 | — | 13.6 | 7.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 7.0 | 6.4 | 7.4 | 0.7× | 11.4 | 6.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 14.7 | 14.7 | 14.7 | 1.5× | 17.2 | 9.4 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 15.9 | 13.9 | 16.8 | — | 25.9 | 7.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 10.2 | 9.7 | 12.9 | 0.6× | 15.0 | 6.0 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 19.4 | 18.3 | 19.5 | 1.2× | 22.3 | 13.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.4 | 4.9 | 6.4 | — | 7.1 | 7.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.4 | 3.3 | 3.5 | 0.5× | 3.2 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 12.9 | 12.6 | 12.9 | — | 10.9 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 21.3 | 20.3 | 21.3 | — | 20.1 | 9.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 31.7 | 27.3 | 32.0 | — | 29.7 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 38.6 | 34.7 | 44.7 | — | 43.1 | 16.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 242 | 239 | 243 | — | 240 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.0 | 14.9 | 15.2 | — | 14.4 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 125 | 133 | — | 100% | 321 | 318 | 324 | — | 325 | 31.7 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 328 | 323 | 328 | — | 327 | 31.6 |
| raw pytest | 4 | 407 | 411 | — | 100% | 317 | 316 | 317 | — | 316 | 31.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 27.2 | 27.2 | 27.3 | — | 36.1 | 17.3 |
| rtk cargo test | 4 | 217 | 221 | — | 100% | 39.9 | 38.5 | 39.9 | — | 47.9 | 17.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 24.1 | 23.6 | 24.1 | — | 34.5 | 17.4 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 792 | 781 | 793 | — | 1,584 | 246.9 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 791 | 786 | 791 | — | 1,580 | 249.3 |
| raw tsc | 5 | 77 | 82 | — | 100% | 779 | 772 | 781 | — | 1,575 | 247.8 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 176 | 172 | 176 | — | 225 | 86.2 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 180 | 175 | 180 | — | 226 | 85.1 |
| raw eslint | 2 | 127 | 129 | — | 100% | 171 | 167 | 173 | — | 222 | 86.6 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 731 | 738 | — | 100% | 1,549 | 1,522 | 1,551 | — | 4,442 | 125.5 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,539 | 1,530 | 1,552 | — | 4,413 | 124.1 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,535 | 1,520 | 1,537 | — | 4,394 | 125.3 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 893 | 880 | 899 | — | 2,190 | 136.5 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 884 | 857 | 890 | — | 2,154 | 137.2 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 888 | 884 | 893 | — | 2,175 | 135.8 |
| rtk jest | 3 | 1,503 | 1,506 | — | 100% | 815 | 789 | 842 | — | 2,056 | 134.6 |
| raw npm test | 2 | 752 | 754 | — | 100% | 870 | 855 | 881 | — | 2,149 | 135.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 607 | 574 | 710 | — | 928 | 232.5 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 820 | 803 | 821 | — | 1,395 | 235.5 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 772 | 748 | 778 | — | 1,352 | 234.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 421 | 410 | 424 | — | 760 | 231.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 438 | 426 | 453 | — | 830 | 230.0 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 633 | 605 | 635 | — | 1,120 | 233.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 613 | 581 | 628 | — | 1,089 | 232.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 3.0 | 7.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 416 | 404 | 416 | — | 757 | 231.7 |
| agent-browser (4 calls) | 32 | 160 | 192 | — | 100% | 621 | 598 | 626 | — | 1,118 | 233.3 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 610 | 582 | 633 | — | 1,092 | 231.9 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 412 | 401 | 415 | — | 764 | 232.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 621 | 605 | 624 | — | 1,105 | 231.7 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 611 | 604 | 612 | — | 1,114 | 231.6 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 431 | 414 | 443 | — | 788 | 231.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 641 | 606 | 642 | — | 1,139 | 232.7 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 635 | 613 | 638 | — | 1,122 | 232.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 5.2 | 11.7 |
| console | 3.8 | 10.9 |
| screenshot #card | 33.0 | 49.7 |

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
