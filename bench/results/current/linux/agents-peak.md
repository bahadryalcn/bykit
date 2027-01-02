# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.40; commit: e5552e8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.112
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 4.8 | 4.7 | 4.9 | — | 4.3 | 9.5 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 4.4 | 4.4 | 4.9 | — | 4.1 | 9.2 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 13.1 | 12.9 | 14.0 | 3.0× | 11.6 | 10.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 22.7 | 22.1 | 32.8 | — | 17.3 | 15.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 14.2 | 14.1 | 15.0 | 3.2× | 12.8 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 7.1 | 6.6 | 7.6 | 1.6× | 6.8 | 5.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.0 | 3.9 | 4.1 | — | 3.5 | 8.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.8 | 3.6 | 4.2 | — | 3.3 | 8.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.6 | 6.9 | 8.3 | — | 5.9 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.7 | 6.6 | 8.5 | — | 5.8 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 5.9 | 5.6 | 5.9 | — | 4.3 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 2.8 | 2.8 | 3.2 | — | 2.4 | 7.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.6 | 6.1 | 7.1 | — | 4.5 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.8 | 6.1 | 7.1 | — | 4.9 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 6.4 | 6.4 | 6.5 | — | 5.9 | 7.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 6.2 | 6.1 | 6.5 | 1.0× | 5.8 | 7.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 4.6 | 4.5 | 4.6 | 0.7× | 4.1 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 10.4 | 9.7 | 11.7 | 1.6× | 8.8 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 7.2 | 6.7 | 7.3 | — | 8.3 | 8.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 5.1 | 5.0 | 5.4 | 0.7× | 4.6 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 11.0 | 10.8 | 12.7 | 1.5× | 9.8 | 9.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 4.5 | 4.5 | 4.6 | — | 4.2 | 7.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 4.3 | 4.2 | 4.4 | 0.9× | 4.0 | 7.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 2.6 | 2.5 | 2.6 | 0.6× | 2.1 | 5.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 9.6 | 9.5 | 10.5 | — | 8.1 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 126 | 134 | — | 100% | 16.3 | 16.1 | 16.3 | — | 15.3 | 9.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 20.7 | 20.2 | 21.9 | — | 18.7 | 14.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 22.0 | 21.7 | 23.2 | — | 21.8 | 11.5 |
| rtk summary | 7 | 117 | 124 | — | 57% | 32.2 | 31.4 | 35.6 | — | 31.4 | 14.7 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.8 | 11.8 | 12.0 | — | 11.3 | 9.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 16.5 | 16.3 | 16.9 | — | 37.5 | 10.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 13.7 | 12.9 | 14.2 | — | 34.1 | 9.9 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 37.1 | 33.6 | 38.0 | — | 61.9 | 15.6 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 98.6 | 98.2 | 108 | — | 96.5 | 21.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 71.1 | 70.8 | 71.2 | — | 69.3 | 15.6 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 18.6 | 18.3 | 18.9 | 1.4× | 48.8 | 5.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 5.5 | 5.4 | 5.6 | — | 5.0 | 8.8 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 5.1 | 5.1 | 5.6 | — | 4.7 | 8.9 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 7.9 | 7.6 | 10.2 | — | 6.8 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 8.8 | 8.2 | 9.0 | — | 7.2 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.0 | 6.8 | 8.4 | — | 5.6 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.0 | 2.8 | 3.2 | — | 2.4 | 7.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.4 | 5.6 | 6.8 | — | 4.8 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.7 | 5.7 | 7.2 | — | 5.0 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 8.4 | 8.2 | 9.0 | — | 13.7 | 7.0 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 8.6 | 7.7 | 12.6 | 1.0× | 13.6 | 7.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 6.2 | 6.0 | 8.3 | 0.7× | 11.2 | 5.9 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 13.7 | 13.7 | 14.0 | 1.6× | 16.7 | 9.4 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 15.5 | 12.7 | 16.9 | — | 25.9 | 8.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 10.3 | 9.6 | 11.9 | 0.7× | 14.8 | 6.0 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 17.7 | 16.9 | 21.9 | 1.1× | 21.4 | 13.9 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 5.4 | 5.3 | 5.4 | — | 5.8 | 7.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 5.0 | 5.0 | 5.6 | 0.9× | 5.6 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.4 | 3.4 | 3.4 | 0.6× | 3.2 | 5.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 11.7 | 11.6 | 12.1 | — | 10.8 | 10.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 136 | 144 | — | 100% | 21.1 | 21.1 | 22.7 | — | 21.0 | 10.0 |
| rtk test | 7 | 127 | 134 | — | 14% | 30.6 | 27.5 | 30.8 | — | 29.0 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 38.2 | 34.7 | 39.7 | — | 43.7 | 16.7 |
| rtk summary | 7 | 127 | 134 | — | 57% | 243 | 242 | 247 | — | 243 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.0 | 14.8 | 15.4 | — | 14.4 | 9.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 116 | 124 | — | 100% | 327 | 319 | 329 | — | 328 | 31.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 330 | 321 | 331 | — | 328 | 31.6 |
| raw pytest | 4 | 408 | 412 | — | 100% | 320 | 319 | 320 | — | 319 | 31.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 119 | 125 | — | 100% | 27.3 | 27.2 | 27.5 | — | 36.5 | 17.3 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 38.5 | 38.5 | 38.8 | — | 48.4 | 17.3 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 24.1 | 23.7 | 24.2 | — | 35.2 | 17.3 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 99.7 | 93.4 | 101 | — | 112 | 50.0 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 92.9 | 87.3 | 94.2 | — | 109 | 50.0 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 788 | 770 | 803 | — | 1,587 | 246.5 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 789 | 782 | 794 | — | 1,577 | 247.9 |
| raw tsc | 5 | 77 | 82 | — | 100% | 780 | 773 | 781 | — | 1,570 | 246.8 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 177 | 173 | 178 | — | 227 | 85.3 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 187 | 177 | 192 | — | 229 | 85.4 |
| raw eslint | 2 | 130 | 132 | — | 100% | 175 | 169 | 183 | — | 224 | 86.1 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 727 | 734 | — | 100% | 1,586 | 1,572 | 1,587 | — | 4,517 | 127.2 |
| rtk vitest ¹ | 5 | 43 | 48 | — | 0% | 1,617 | 1,553 | 1,637 | — | 4,526 | 125.4 |
| raw vitest | 3 | 1,415 | 1,418 | — | 100% | 1,583 | 1,573 | 1,599 | — | 4,506 | 126.3 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 157 | 163 | — | 100% | 903 | 891 | 906 | — | 2,199 | 132.4 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 899 | 883 | 913 | — | 2,196 | 134.5 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 892 | 885 | 903 | — | 2,169 | 135.3 |
| rtk jest | 3 | 1,507 | 1,510 | — | 100% | 813 | 807 | 814 | — | 2,052 | 135.5 |
| raw npm test | 2 | 752 | 754 | — | 100% | 884 | 880 | 893 | — | 2,170 | 135.4 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 134 | 176 | — | 4/4 PNGs | 598 | 547 | 607 | — | 890 | 222.4 |
| agent-browser (12 calls) ¹ | 113 | 148 | 261 | — | 4/4 PNGs | 822 | 803 | 837 | — | 1,353 | 225.4 |
| agent-browser batch (1 call) | 119 | 148 | 267 | — | 4/4 PNGs | 753 | 696 | 763 | — | 1,290 | 224.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 405 | 398 | 405 | — | 720 | 221.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 427 | 403 | 438 | — | 806 | 221.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 669 | 648 | 673 | — | 1,199 | 223.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 605 | 602 | 648 | — | 1,071 | 223.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 3.1 | 7.2 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 398 | 376 | 414 | — | 708 | 220.6 |
| agent-browser (4 calls) | 32 | 162 | 194 | — | 100% | 603 | 593 | 620 | — | 1,086 | 221.7 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 590 | 555 | 595 | — | 1,021 | 222.9 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 404 | 387 | 460 | — | 704 | 221.2 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 637 | 628 | 768 | — | 1,117 | 222.6 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 696 | 591 | 830 | — | 1,099 | 222.1 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 456 | 418 | 533 | — | 726 | 221.2 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 624 | 507 | 645 | — | 1,115 | 223.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 625 | 594 | 719 | — | 1,118 | 224.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.9 | 9.4 |
| console | 4.1 | 9.7 |
| screenshot #card | 32.7 | 33.9 |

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
