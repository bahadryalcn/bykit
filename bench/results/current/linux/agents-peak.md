# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1018-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.25; commit: 65d469f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 3.1 | 3.0 | 3.1 | — | 3.6 | 9.5 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 3.0 | 2.8 | 3.1 | — | 2.7 | 9.1 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 8.4 | 7.3 | 9.0 | 2.8× | 7.9 | 10.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 12.9 | 12.7 | 13.9 | — | 9.7 | 11.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 7.9 | 6.2 | 8.4 | 2.6× | 6.9 | 10.5 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 4.3 | 3.8 | 4.3 | 1.4× | 3.9 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 7.9 | 7.6 | 8.2 | — | 7.5 | 10.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.6 | 7.6 | 7.7 | — | 7.3 | 10.9 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 5.0 | 4.6 | 5.1 | — | 4.3 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 4.7 | 3.8 | 5.1 | — | 3.6 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 3.8 | 3.5 | 5.5 | — | 3.0 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 1.9 | 1.8 | 1.9 | — | 1.6 | 7.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 3.9 | 3.9 | 4.1 | — | 2.9 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 4.3 | 3.3 | 6.1 | — | 3.1 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 4.3 | 4.1 | 4.3 | — | 3.8 | 7.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 3.4 | 3.0 | 3.4 | 0.8× | 2.9 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 6.3 | 6.3 | 6.8 | 1.5× | 5.5 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 5.6 | 5.4 | 6.5 | — | 6.2 | 7.8 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 3.3 | 3.2 | 3.6 | 0.6× | 3.0 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 6.3 | 6.0 | 7.7 | 1.1× | 6.0 | 9.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 4.3 | 3.3 | 4.7 | — | 4.3 | 7.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 1.8 | 1.8 | 1.9 | 0.4× | 1.5 | 5.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 6.3 | 5.5 | 7.7 | — | 5.4 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 12.7 | 12.7 | 12.8 | — | 12.1 | 9.4 |
| rtk test | 7 | 118 | 125 | — | 14% | 15.8 | 14.9 | 17.2 | — | 13.6 | 14.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 14.1 | 13.7 | 16.7 | — | 15.6 | 11.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 27.0 | 26.2 | 29.3 | — | 26.8 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 9.2 | 9.2 | 9.4 | — | 8.9 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 16.0 | 14.7 | 16.3 | — | 28.5 | 10.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 11.4 | 10.6 | 11.9 | — | 24.0 | 10.3 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 23.1 | 22.4 | 23.5 | — | 37.4 | 15.6 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 61.4 | 61.2 | 61.7 | — | 58.7 | 21.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 36.2 | 35.3 | 39.2 | — | 36.0 | 15.5 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 13.2 | 11.6 | 13.2 | 1.1× | 29.3 | 5.4 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 10.5 | 10.3 | 10.5 | — | 9.9 | 11.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.0 | 9.8 | 10.2 | — | 9.6 | 11.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 5.6 | 5.3 | 5.6 | — | 4.7 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 5.8 | 5.8 | 6.5 | — | 4.9 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 3.6 | 3.4 | 4.7 | — | 3.0 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.2 | 2.1 | 2.3 | — | 1.7 | 7.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 4.8 | 4.8 | 5.0 | — | 3.3 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 3.9 | 3.6 | 4.0 | — | 3.1 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 6.4 | 5.4 | 6.6 | — | 7.7 | 7.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 4.2 | 4.0 | 4.6 | 0.7× | 6.4 | 6.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 8.1 | 7.7 | 8.7 | 1.3× | 9.3 | 9.2 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 8.4 | 7.7 | 8.9 | — | 13.8 | 7.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 5.6 | 5.5 | 5.9 | 0.7× | 7.6 | 6.0 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 10.4 | 10.2 | 10.4 | 1.2× | 10.8 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 4.7 | 4.4 | 5.0 | — | 5.6 | 7.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.4 | 2.4 | 2.5 | 0.5× | 2.4 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 8.4 | 6.8 | 9.7 | — | 7.6 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 18.2 | 17.5 | 18.3 | — | 17.2 | 9.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 22.4 | 22.0 | 23.9 | — | 22.3 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 28.4 | 27.2 | 28.5 | — | 32.6 | 16.7 |
| rtk summary | 7 | 127 | 134 | — | 57% | 222 | 220 | 222 | — | 221 | 15.9 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 12.7 | 12.6 | 13.9 | — | 12.3 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 122 | 130 | — | 100% | 285 | 280 | 286 | — | 285 | 31.9 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 279 | 276 | 280 | — | 279 | 31.8 |
| raw pytest | 4 | 406 | 410 | — | 100% | 278 | 275 | 278 | — | 277 | 31.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 19.7 | 19.5 | 20.9 | — | 27.0 | 17.5 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 26.8 | 25.3 | 28.0 | — | 32.2 | 17.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 17.3 | 16.3 | 17.4 | — | 23.6 | 17.6 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 659 | 644 | 661 | — | 1,444 | 247.5 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 668 | 665 | 674 | — | 1,457 | 249.0 |
| raw tsc | 5 | 77 | 82 | — | 100% | 666 | 651 | 670 | — | 1,444 | 248.8 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 155 | 152 | 155 | — | 202 | 86.3 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 162 | 157 | 165 | — | 210 | 89.5 |
| raw eslint | 2 | 124 | 126 | — | 100% | 151 | 148 | 153 | — | 199 | 85.7 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 726 | 733 | — | 100% | 1,337 | 1,326 | 1,340 | — | 3,835 | 128.0 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 1,335 | 1,318 | 1,341 | — | 3,844 | 122.8 |
| raw vitest | 3 | 1,407 | 1,410 | — | 100% | 1,340 | 1,320 | 1,347 | — | 3,853 | 124.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 810 | 737 | 822 | — | 1,917 | 133.5 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 811 | 793 | 812 | — | 1,901 | 135.6 |
| rtk test npm test | 5 | 110 | 115 | — | 57% | 815 | 794 | 816 | — | 1,904 | 135.3 |
| rtk jest | 3 | 1,503 | 1,506 | — | 100% | 732 | 660 | 751 | — | 1,815 | 137.8 |
| raw npm test | 2 | 752 | 754 | — | 100% | 799 | 789 | 801 | — | 1,884 | 136.9 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 499 | 469 | 615 | — | 720 | 225.6 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 699 | 689 | 701 | — | 1,093 | 227.9 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 683 | 659 | 697 | — | 1,055 | 227.8 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 334 | 325 | 346 | — | 581 | 223.3 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 355 | 351 | 356 | — | 647 | 222.2 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 549 | 510 | 573 | — | 916 | 223.9 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 529 | 470 | 530 | — | 859 | 224.7 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 2.7 | 7.2 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 327 | 323 | 330 | — | 590 | 223.6 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 509 | 487 | 561 | — | 894 | 225.1 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 488 | 469 | 554 | — | 855 | 223.8 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 331 | 324 | 341 | — | 592 | 223.9 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 557 | 495 | 561 | — | 934 | 226.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 537 | 473 | 549 | — | 881 | 225.3 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 344 | 333 | 356 | — | 594 | 223.3 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 529 | 506 | 540 | — | 882 | 226.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 521 | 488 | 553 | — | 869 | 224.6 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.5 | 7.2 |
| console | 2.6 | 7.8 |
| screenshot #card | 32.5 | 49.4 |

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
