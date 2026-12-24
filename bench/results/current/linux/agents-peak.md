# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.35; commit: 39cd9e3; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 6.4 | 5.3 | 6.8 | — | 6.2 | 9.3 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 5.4 | 5.1 | 5.4 | — | 4.8 | 9.1 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 14.1 | 13.4 | 15.3 | 2.6× | 14.5 | 10.5 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 28.0 | 25.5 | 29.4 | — | 21.3 | 14.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 14.3 | 13.0 | 14.4 | 2.7× | 12.6 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 9.0 | 7.2 | 10.3 | 1.7× | 8.1 | 5.4 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.7 | 4.7 | 4.8 | — | 4.2 | 8.8 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 4.4 | 4.4 | 6.0 | — | 4.0 | 8.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.3 | 8.2 | 9.4 | — | 6.9 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.6 | 7.4 | 9.8 | — | 6.3 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 8.4 | 8.2 | 8.5 | — | 5.7 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.6 | 3.5 | 3.6 | — | 2.9 | 7.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 6.7 | 6.6 | 6.9 | — | 4.9 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.5 | 6.0 | 6.6 | — | 5.0 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 8.6 | 8.1 | 9.4 | — | 7.9 | 7.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 7.4 | 7.1 | 7.8 | 0.9× | 6.9 | 7.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 5.5 | 5.4 | 5.6 | 0.6× | 5.0 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 12.1 | 11.6 | 13.1 | 1.4× | 10.4 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 8.9 | 7.8 | 9.1 | — | 10.0 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 5.8 | 5.8 | 9.8 | 0.7× | 5.6 | 5.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 13.8 | 13.1 | 14.1 | 1.5× | 11.2 | 9.2 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.8 | 5.8 | 7.1 | — | 5.6 | 7.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 5.0 | 4.9 | 5.8 | 0.7× | 4.8 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.0 | 3.0 | 3.3 | 0.4× | 2.6 | 5.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 11.6 | 10.3 | 11.8 | — | 9.9 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 18.3 | 18.2 | 19.5 | — | 17.5 | 9.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 24.5 | 24.2 | 24.5 | — | 22.0 | 14.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 24.7 | 24.2 | 28.4 | — | 26.6 | 11.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 40.2 | 39.8 | 40.5 | — | 38.7 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 13.5 | 13.4 | 13.7 | — | 12.9 | 9.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 22.5 | 21.6 | 23.1 | — | 47.1 | 11.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 16.5 | 16.3 | 17.1 | — | 42.8 | 10.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 42.5 | 41.6 | 42.7 | — | 77.2 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 110 | 109 | 116 | — | 108 | 21.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 75.4 | 75.2 | 82.7 | — | 76.5 | 15.8 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 22.2 | 21.0 | 22.3 | 1.3× | 61.1 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 7.5 | 6.4 | 8.1 | — | 6.3 | 8.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 6.3 | 6.0 | 8.4 | — | 6.0 | 8.9 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.6 | 8.3 | 9.6 | — | 7.5 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 11.2 | 10.2 | 11.5 | — | 9.0 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.1 | 7.0 | 8.4 | — | 5.8 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.2 | 3.1 | 3.6 | — | 2.7 | 7.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 7.0 | 6.1 | 7.2 | — | 5.4 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 6.5 | 5.7 | 7.9 | — | 5.3 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 9.8 | 9.7 | 10.8 | — | 16.1 | 7.1 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 9.6 | 9.1 | 10.6 | 1.0× | 15.6 | 7.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 7.3 | 7.2 | 7.9 | 0.7× | 13.3 | 6.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 17.2 | 16.9 | 17.2 | 1.7× | 19.7 | 9.4 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 17.0 | 15.5 | 17.3 | — | 30.2 | 8.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 11.7 | 11.2 | 12.8 | 0.7× | 17.9 | 6.2 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 22.3 | 20.5 | 22.6 | 1.3× | 25.1 | 14.0 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 7.2 | 6.5 | 7.7 | — | 7.7 | 7.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 6.2 | 6.0 | 7.9 | 0.9× | 7.4 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.9 | 3.9 | 4.1 | 0.6× | 3.9 | 6.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 15.4 | 13.8 | 16.9 | — | 12.5 | 10.2 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 26.4 | 26.2 | 26.5 | — | 25.3 | 9.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 37.8 | 35.7 | 38.3 | — | 35.5 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 42.6 | 40.8 | 44.9 | — | 49.9 | 16.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 317 | 315 | 321 | — | 317 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 17.0 | 17.0 | 17.7 | — | 16.6 | 9.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 435 | 433 | 436 | — | 438 | 31.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 445 | 440 | 449 | — | 446 | 31.7 |
| raw pytest | 4 | 407 | 411 | — | 100% | 435 | 429 | 439 | — | 435 | 31.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 34.7 | 34.5 | 35.7 | — | 48.3 | 17.3 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 48.3 | 46.5 | 49.6 | — | 62.5 | 17.0 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 31.2 | 30.6 | 31.2 | — | 46.8 | 17.3 |

#### TypeScript: tsrs on 40 files, 3 errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 130 | 126 | 130 | — | 151 | 50.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 120 | 114 | 125 | — | 139 | 50.1 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,049 | 1,027 | 1,058 | — | 2,079 | 247.1 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,043 | 1,021 | 1,046 | — | 2,055 | 245.3 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,040 | 1,023 | 1,054 | — | 2,100 | 245.9 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 220 | 218 | 223 | — | 285 | 85.5 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 228 | 225 | 231 | — | 285 | 84.4 |
| raw eslint | 2 | 127 | 129 | — | 100% | 219 | 217 | 219 | — | 278 | 85.5 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 733 | 740 | — | 100% | 2,081 | 2,052 | 2,102 | — | 5,983 | 127.4 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 2,045 | 2,030 | 2,068 | — | 5,936 | 124.8 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 2,083 | 2,045 | 2,101 | — | 5,961 | 125.3 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | — | 100% | 1,176 | 1,166 | 1,189 | — | 2,904 | 134.6 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,183 | 1,127 | 1,210 | — | 2,916 | 134.2 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 1,198 | 1,192 | 1,217 | — | 2,884 | 134.9 |
| rtk jest | 3 | 1,506 | 1,509 | — | 100% | 1,081 | 1,000 | 1,091 | — | 2,761 | 134.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,166 | 1,154 | 1,169 | — | 2,865 | 132.6 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 784 | 640 | 787 | — | 1,148 | 221.7 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 917 | 882 | 944 | — | 1,720 | 224.0 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 866 | 810 | 877 | — | 1,616 | 224.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 494 | 483 | 504 | — | 930 | 220.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 559 | 546 | 559 | — | 1,054 | 220.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 758 | 731 | 784 | — | 1,445 | 223.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 718 | 693 | 724 | — | 1,354 | 222.1 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 106 | 106 | 106 | — | 3.6 | 7.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 488 | 474 | 489 | — | 938 | 220.8 |
| agent-browser (4 calls) | 32 | 156 | 188 | — | 100% | 706 | 674 | 710 | — | 1,339 | 222.1 |
| agent-browser batch (1 call) | 34 | 155 | 189 | — | 100% | 669 | 647 | 702 | — | 1,329 | 221.5 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 488 | 471 | 496 | — | 938 | 220.2 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 722 | 706 | 729 | — | 1,397 | 222.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 692 | 684 | 695 | — | 1,347 | 220.8 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 500 | 485 | 502 | — | 960 | 221.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 709 | 700 | 721 | — | 1,367 | 221.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 692 | 686 | 696 | — | 1,332 | 221.9 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 6.2 | 13.9 |
| console | 4.9 | 14.8 |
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
