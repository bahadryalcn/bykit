# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.27; commit: 3f4949d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.7 | 4.6 | 5.0 | — | 5.7 | 9.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.7 | 4.7 | 5.0 | — | 4.3 | 9.3 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 13.4 | 12.0 | 15.5 | 2.8× | 11.9 | 10.5 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 24.1 | 24.1 | 24.2 | — | 18.1 | 14.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 14.8 | 13.8 | 16.1 | 3.1× | 12.7 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 7.6 | 7.5 | 7.8 | 1.6× | 6.8 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 10.4 | 9.8 | 10.9 | — | 9.6 | 10.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 9.5 | 9.5 | 10.8 | — | 9.3 | 10.9 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.9 | 7.9 | 8.4 | — | 6.3 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.4 | 7.6 | 8.5 | — | 5.6 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 7.2 | 5.9 | 7.8 | — | 5.0 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.9 | 2.9 | 2.9 | — | 2.4 | 7.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.4 | 6.1 | 7.3 | — | 4.6 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.3 | 5.7 | 6.6 | — | 4.7 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 8.0 | 7.1 | 8.8 | — | 6.5 | 7.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 4.7 | 4.7 | 6.1 | 0.6× | 4.6 | 5.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 11.0 | 10.8 | 11.5 | 1.4× | 9.1 | 9.4 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 9.1 | 7.3 | 9.2 | — | 9.1 | 7.6 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 5.1 | 5.1 | 6.4 | 0.6× | 5.0 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 12.8 | 12.0 | 13.7 | 1.4× | 9.6 | 9.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.8 | 5.1 | 6.3 | — | 6.2 | 7.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.7 | 2.6 | 3.3 | 0.5× | 2.3 | 5.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 18.7 | 9.4 | 25.6 | — | 8.6 | 14.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 15.8 | 15.8 | 15.8 | — | 14.9 | 9.4 |
| rtk test | 7 | 118 | 125 | — | 14% | 104 | 31.4 | 116 | — | 20.5 | 14.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 31.6 | 29.6 | 148 | — | 22.6 | 15.5 |
| rtk summary | 7 | 117 | 124 | — | 57% | 39.8 | 37.5 | 86.5 | — | 33.3 | 14.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 12.0 | 11.9 | 12.1 | — | 11.4 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 21.2 | 20.4 | 21.4 | — | 46.0 | 11.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 16.4 | 15.8 | 17.3 | — | 42.0 | 10.2 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 37.1 | 34.6 | 43.7 | — | 63.5 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 99.5 | 98.8 | 101 | — | 96.2 | 21.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 71.7 | 71.1 | 74.4 | — | 70.9 | 15.6 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 18.6 | 17.6 | 19.2 | 1.1× | 49.6 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 13.0 | 12.5 | 13.3 | — | 12.3 | 11.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.0 | 11.9 | 12.3 | — | 11.5 | 11.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.2 | 8.6 | 10.1 | — | 7.0 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.8 | 8.9 | 12.7 | — | 7.5 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.6 | 6.8 | 9.7 | — | 5.5 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.8 | 2.8 | 3.0 | — | 2.3 | 7.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.9 | 5.6 | 7.4 | — | 5.0 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.7 | 5.6 | 7.5 | — | 4.6 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 10.0 | 8.3 | 10.0 | — | 14.0 | 7.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 7.0 | 6.9 | 7.2 | 0.7× | 11.5 | 5.9 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 15.0 | 14.3 | 15.2 | 1.5× | 18.0 | 9.4 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 17.5 | 13.2 | 17.5 | — | 26.4 | 7.7 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 10.7 | 10.0 | 11.5 | 0.6× | 15.7 | 6.0 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 18.5 | 17.8 | 19.7 | 1.1× | 21.7 | 12.4 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.7 | 5.0 | 7.0 | — | 7.7 | 7.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.3 | 3.3 | 3.9 | 0.5× | 3.3 | 5.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 13.3 | 12.4 | 14.1 | — | 11.1 | 10.3 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 21.4 | 21.2 | 21.6 | — | 20.3 | 9.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 29.6 | 29.4 | 29.7 | — | 29.1 | 16.2 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 38.1 | 34.8 | 38.7 | — | 43.9 | 16.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 241 | 239 | 243 | — | 239 | 15.9 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.0 | 15.0 | 15.1 | — | 14.4 | 9.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 326 | 322 | 335 | — | 337 | 31.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 332 | 328 | 332 | — | 333 | 31.6 |
| raw pytest | 4 | 407 | 411 | — | 100% | 323 | 319 | 323 | — | 323 | 31.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 27.4 | 27.2 | 27.5 | — | 36.3 | 17.6 |
| rtk cargo test | 4 | 211 | 215 | — | 100% | 39.2 | 37.7 | 39.3 | — | 48.0 | 17.5 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 24.7 | 24.6 | 25.1 | — | 34.7 | 17.6 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 790 | 783 | 799 | — | 1,608 | 246.5 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 795 | 793 | 797 | — | 1,592 | 246.0 |
| raw tsc | 5 | 77 | 82 | — | 100% | 791 | 779 | 792 | — | 1,588 | 245.3 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 177 | 174 | 178 | — | 226 | 86.2 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 185 | 180 | 187 | — | 230 | 85.8 |
| raw eslint | 2 | 127 | 129 | — | 100% | 172 | 169 | 173 | — | 220 | 86.1 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 730 | 737 | — | 100% | 1,560 | 1,540 | 1,561 | — | 4,459 | 125.7 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,558 | 1,553 | 1,567 | — | 4,475 | 125.2 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,562 | 1,555 | 1,564 | — | 4,483 | 125.0 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 164 | 170 | — | 100% | 909 | 896 | 918 | — | 2,212 | 134.5 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 888 | 877 | 890 | — | 2,196 | 137.4 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 910 | 892 | 914 | — | 2,202 | 135.6 |
| rtk jest | 3 | 1,506 | 1,509 | — | 100% | 810 | 798 | 812 | — | 2,087 | 137.9 |
| raw npm test | 2 | 752 | 754 | — | 100% | 873 | 856 | 886 | — | 2,176 | 135.5 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 710 | 694 | 779 | — | 960 | 232.0 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 841 | 832 | 904 | — | 1,441 | 235.5 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 808 | 786 | 879 | — | 1,405 | 234.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 454 | 417 | 663 | — | 788 | 230.3 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 494 | 456 | 494 | — | 883 | 230.3 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 641 | 625 | 700 | — | 1,207 | 232.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 689 | 603 | 712 | — | 1,218 | 232.7 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 106 | — | 3.2 | 11.1 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 428 | 427 | 442 | — | 784 | 230.7 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 636 | 596 | 684 | — | 1,127 | 232.6 |
| agent-browser batch (1 call) | 34 | 160 | 194 | — | 100% | 654 | 594 | 683 | — | 1,138 | 232.8 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 420 | 408 | 421 | — | 774 | 231.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 659 | 623 | 659 | — | 1,167 | 232.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 610 | 606 | 615 | — | 1,126 | 232.3 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 430 | 418 | 446 | — | 784 | 231.1 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 642 | 612 | 651 | — | 1,173 | 232.0 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 623 | 618 | 627 | — | 1,142 | 232.4 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 5.1 | 10.1 |
| console | 4.2 | 10.6 |
| screenshot #card | 33.2 | 49.8 |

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
