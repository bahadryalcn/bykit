# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.22; commit: c77e3d8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 7.1 | 5.1 | 7.4 | — | 6.7 | 8.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 5.4 | 5.2 | 5.4 | — | 4.8 | 8.3 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 14.3 | 13.8 | 14.7 | 2.7× | 14.7 | 10.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 28.7 | 26.6 | 29.3 | — | 20.0 | 15.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 14.7 | 14.4 | 16.0 | 2.8× | 13.4 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 7.8 | 7.6 | 9.0 | 1.5× | 8.5 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 13.0 | 11.6 | 13.0 | — | 11.9 | 10.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 11.6 | 11.0 | 11.6 | — | 10.6 | 10.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 9.0 | 8.1 | 9.3 | — | 7.4 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.7 | 7.7 | 8.6 | — | 6.5 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.7 | 6.7 | 7.9 | — | 5.4 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.3 | 3.3 | 3.3 | — | 2.8 | 7.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.5 | 6.9 | 9.1 | — | 5.7 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 8.0 | 5.8 | 9.1 | — | 5.1 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 7.9 | 7.4 | 8.0 | — | 7.0 | 7.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 5.4 | 5.2 | 7.3 | 0.7× | 5.5 | 5.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 12.6 | 12.5 | 13.3 | 1.6× | 11.5 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 9.3 | 8.6 | 9.5 | — | 10.2 | 7.6 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 5.8 | 5.8 | 7.0 | 0.6× | 5.6 | 5.4 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 13.7 | 13.2 | 14.8 | 1.5× | 10.9 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.1 | 5.5 | 6.1 | — | 7.0 | 7.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.0 | 3.0 | 3.3 | 0.5× | 2.5 | 5.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 12.0 | 11.3 | 23.9 | — | 10.4 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 135 | 143 | — | 100% | 17.8 | 17.6 | 19.1 | — | 17.1 | 9.2 |
| rtk test | 7 | 118 | 125 | — | 14% | 25.7 | 25.2 | 31.1 | — | 24.3 | 14.7 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 29.3 | 26.7 | 30.6 | — | 27.9 | 11.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 41.8 | 40.0 | 46.1 | — | 40.7 | 14.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 13.3 | 13.3 | 13.8 | — | 12.9 | 9.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 23.4 | 23.3 | 23.6 | — | 53.3 | 10.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 18.6 | 17.7 | 19.4 | — | 48.5 | 9.3 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 41.2 | 41.2 | 41.4 | — | 76.3 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 113 | 112 | 119 | — | 111 | 21.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 76.7 | 75.3 | 82.4 | — | 76.7 | 15.6 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 22.9 | 21.6 | 23.0 | 1.2× | 61.1 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 15.1 | 14.7 | 15.4 | — | 14.4 | 10.6 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 14.6 | 14.3 | 15.6 | — | 14.2 | 10.8 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 10.2 | 9.5 | 10.2 | — | 8.0 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 10.0 | 9.8 | 11.8 | — | 8.9 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 9.2 | 7.3 | 9.3 | — | 5.7 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.2 | 3.1 | 3.8 | — | 2.7 | 7.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.6 | 7.1 | 7.7 | — | 5.7 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.6 | 6.9 | 8.5 | — | 5.4 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 10.5 | 8.8 | 11.3 | — | 16.0 | 7.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 8.1 | 7.9 | 9.2 | 0.8× | 13.5 | 6.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 15.7 | 14.4 | 16.4 | 1.5× | 19.7 | 9.2 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 19.5 | 16.7 | 19.8 | — | 32.1 | 7.7 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 12.8 | 12.6 | 15.9 | 0.7× | 20.0 | 6.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 22.5 | 22.0 | 24.9 | 1.2× | 27.0 | 14.1 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 7.8 | 6.6 | 9.3 | — | 9.4 | 7.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 4.3 | 4.0 | 6.8 | 0.5× | 4.3 | 6.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 15.4 | 14.2 | 15.4 | — | 13.8 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 25.4 | 25.3 | 25.7 | — | 24.1 | 9.3 |
| rtk test | 7 | 127 | 134 | — | 14% | 37.8 | 32.2 | 38.1 | — | 35.5 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 40.8 | 40.5 | 41.0 | — | 50.6 | 16.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 317 | 311 | 323 | — | 316 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 17.6 | 17.4 | 18.3 | — | 17.1 | 9.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 446 | 438 | 450 | — | 450 | 31.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 445 | 436 | 446 | — | 444 | 31.6 |
| raw pytest | 4 | 406 | 410 | — | 100% | 443 | 432 | 447 | — | 444 | 31.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 128 | 134 | — | 100% | 34.6 | 34.5 | 34.8 | — | 48.5 | 17.6 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 49.5 | 47.2 | 52.2 | — | 63.8 | 17.5 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 31.2 | 30.7 | 31.4 | — | 46.5 | 17.6 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,047 | 1,042 | 1,063 | — | 2,098 | 243.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,056 | 1,048 | 1,056 | — | 2,076 | 244.8 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,068 | 1,027 | 1,070 | — | 2,095 | 243.8 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 227 | 220 | 227 | — | 294 | 87.0 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 237 | 229 | 237 | — | 299 | 86.0 |
| raw eslint | 2 | 124 | 126 | — | 100% | 227 | 221 | 229 | — | 290 | 85.5 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 727 | 734 | — | 100% | 2,056 | 2,037 | 2,069 | — | 5,897 | 126.7 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 2,065 | 2,024 | 2,074 | — | 5,922 | 123.0 |
| raw vitest | 3 | 1,409 | 1,412 | — | 100% | 2,035 | 2,023 | 2,037 | — | 5,861 | 124.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 1,192 | 1,158 | 1,197 | — | 2,890 | 135.3 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,173 | 1,113 | 1,192 | — | 2,865 | 132.4 |
| rtk test npm test | 5 | 109 | 114 | — | 57% | 1,173 | 1,137 | 1,184 | — | 2,869 | 132.5 |
| rtk jest | 3 | 1,504 | 1,507 | — | 100% | 1,067 | 999 | 1,079 | — | 2,742 | 135.2 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,177 | 1,102 | 1,191 | — | 2,861 | 135.1 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 687 | 673 | 791 | — | 1,173 | 226.1 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 939 | 919 | 941 | — | 1,749 | 227.4 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 853 | 843 | 865 | — | 1,640 | 227.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 555 | 541 | 558 | — | 964 | 223.0 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 610 | 587 | 614 | — | 1,057 | 221.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 747 | 725 | 768 | — | 1,448 | 226.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 712 | 705 | 716 | — | 1,346 | 225.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 106 | 106 | 107 | — | 3.6 | 10.1 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 517 | 499 | 534 | — | 965 | 223.8 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 723 | 684 | 736 | — | 1,398 | 225.9 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 699 | 677 | 713 | — | 1,367 | 224.9 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 497 | 485 | 512 | — | 966 | 222.9 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 732 | 714 | 746 | — | 1,425 | 226.4 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 717 | 685 | 718 | — | 1,361 | 225.7 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 520 | 485 | 534 | — | 986 | 223.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 735 | 696 | 739 | — | 1,435 | 225.7 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 702 | 674 | 707 | — | 1,348 | 226.2 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 6.3 | 13.0 |
| console | 5.4 | 15.4 |
| screenshot #card | 33.0 | 50.1 |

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
