# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.32; commit: a22a32a; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 4.2 | 4.1 | 4.6 | — | 5.1 | 108.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 4.1 | 4.0 | 4.9 | — | 4.1 | 108.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 14.1 | 13.2 | 14.3 | 3.4× | 14.3 | 108.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 29.2 | 28.8 | 30.8 | — | 21.4 | 108.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 15.0 | 14.1 | 15.7 | 3.6× | 13.6 | 108.9 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.7 | 6.5 | 7.4 | 1.6× | 7.8 | 108.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.0 | 3.9 | 4.5 | — | 3.7 | 109.1 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.7 | 3.4 | 3.9 | — | 3.3 | 109.1 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.5 | 7.5 | 8.9 | — | 6.9 | 109.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.8 | 6.6 | 9.9 | — | 6.4 | 109.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 7.0 | 5.4 | 8.8 | — | 4.8 | 109.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.8 | 2.3 | 3.6 | — | 2.2 | 109.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 7.2 | 6.5 | 8.1 | — | 4.9 | 109.1 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.7 | 5.3 | 5.9 | — | 4.5 | 109.1 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 7.9 | 6.4 | 9.0 | — | 7.4 | 109.2 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 6.6 | 6.5 | 6.8 | 0.8× | 6.5 | 109.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 4.7 | 4.4 | 4.8 | 0.6× | 4.3 | 109.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 12.2 | 10.6 | 13.3 | 1.5× | 10.8 | 109.2 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 8.4 | 7.0 | 9.5 | — | 10.4 | 109.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 5.2 | 4.9 | 6.1 | 0.6× | 5.2 | 109.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 12.5 | 11.6 | 13.5 | 1.5× | 11.3 | 109.2 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 6.0 | 3.8 | 6.1 | — | 4.9 | 109.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.1 | 3.8 | 4.4 | 0.7× | 4.2 | 109.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.2 | 2.0 | 2.2 | 0.4× | 1.8 | 109.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 11.2 | 9.4 | 11.4 | — | 10.0 | 109.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 19.0 | 18.9 | 19.1 | — | 18.4 | 109.2 |
| rtk test | 7 | 118 | 125 | — | 14% | 26.3 | 23.6 | 27.3 | — | 24.5 | 109.2 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 26.4 | 25.4 | 27.0 | — | 27.5 | 109.2 |
| rtk summary | 7 | 117 | 124 | — | 57% | 41.5 | 40.3 | 42.4 | — | 40.7 | 109.2 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 13.1 | 12.6 | 13.3 | — | 12.8 | 109.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 22.5 | 21.9 | 23.0 | — | 50.3 | 113.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 16.5 | 16.3 | 17.0 | — | 45.1 | 113.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 43.8 | 41.6 | 44.8 | — | 78.5 | 113.0 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 115 | 114 | 116 | — | 112 | 113.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 79.6 | 77.5 | 81.5 | — | 78.8 | 113.0 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 21.4 | 20.5 | 22.3 | 1.3× | 63.3 | 113.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 6.4 | 6.1 | 6.5 | — | 6.0 | 113.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 5.8 | 5.6 | 6.0 | — | 5.4 | 113.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.7 | 8.7 | 10.6 | — | 8.1 | 113.0 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 10.6 | 9.1 | 11.7 | — | 8.7 | 113.0 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.8 | 6.4 | 8.4 | — | 5.4 | 113.0 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.6 | 2.4 | 2.6 | — | 2.2 | 113.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 7.8 | 6.1 | 9.5 | — | 5.9 | 113.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 7.3 | 5.8 | 8.7 | — | 5.4 | 113.0 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 10.3 | 9.6 | 10.5 | — | 17.4 | 114.1 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 10.2 | 9.5 | 10.6 | 1.0× | 17.1 | 114.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 8.1 | 7.2 | 8.3 | 0.8× | 14.9 | 114.1 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 17.6 | 16.6 | 19.4 | 1.7× | 22.8 | 114.1 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 17.9 | 15.8 | 20.0 | — | 32.7 | 114.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 12.1 | 11.4 | 14.2 | 0.7× | 19.3 | 114.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 22.3 | 20.9 | 23.4 | 1.2× | 27.4 | 114.1 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 6.4 | 5.3 | 6.4 | — | 7.1 | 114.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 5.5 | 5.3 | 5.5 | 0.8× | 6.5 | 114.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 3.2 | 3.1 | 3.4 | 0.5× | 3.3 | 114.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 14.0 | 13.2 | 15.3 | — | 13.7 | 114.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 26.7 | 25.6 | 27.0 | — | 25.9 | 114.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 36.3 | 33.4 | 38.0 | — | 36.0 | 114.6 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 47.1 | 42.7 | 48.1 | — | 54.8 | 114.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 320 | 319 | 324 | — | 320 | 114.6 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 17.2 | 16.5 | 17.4 | — | 16.7 | 114.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 124 | 132 | — | 100% | 468 | 454 | 472 | — | 473 | 115.4 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 468 | 462 | 471 | — | 471 | 115.4 |
| raw pytest | 4 | 407 | 411 | — | 100% | 458 | 449 | 458 | — | 458 | 115.4 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 37.5 | 34.9 | 37.9 | — | 51.3 | 115.4 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 51.9 | 48.9 | 52.3 | — | 65.1 | 115.4 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 32.4 | 31.1 | 33.8 | — | 49.4 | 115.4 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,118 | 1,113 | 1,135 | — | 2,248 | 243.6 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,104 | 1,081 | 1,105 | — | 2,195 | 243.4 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,094 | 1,088 | 1,096 | — | 2,200 | 247.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 237 | 233 | 249 | — | 316 | 115.4 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 241 | 237 | 241 | — | 309 | 115.4 |
| raw eslint | 2 | 127 | 129 | — | 100% | 243 | 232 | 245 | — | 314 | 115.4 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 732 | 739 | — | 100% | 2,131 | 2,118 | 2,134 | — | 6,124 | 125.5 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 2,145 | 2,118 | 2,167 | — | 6,169 | 123.4 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 2,129 | 2,113 | 2,161 | — | 6,148 | 127.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 166 | 172 | — | 100% | 1,206 | 1,177 | 1,213 | — | 3,000 | 133.8 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,205 | 1,179 | 1,211 | — | 2,957 | 135.9 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 1,214 | 1,188 | 1,230 | — | 3,001 | 135.1 |
| rtk jest | 3 | 1,507 | 1,510 | — | 100% | 1,075 | 1,055 | 1,075 | — | 2,802 | 133.3 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,201 | 1,190 | 1,210 | — | 2,957 | 134.9 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 685 | 664 | 691 | — | 1,164 | 221.0 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 935 | 897 | 956 | — | 1,773 | 224.5 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 874 | 846 | 915 | — | 1,683 | 223.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 519 | 492 | 520 | — | 980 | 220.6 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 558 | 552 | 559 | — | 1,051 | 218.9 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 737 | 705 | 758 | — | 1,424 | 221.3 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 700 | 690 | 730 | — | 1,378 | 221.9 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 2.8 | 116.7 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 500 | 483 | 523 | — | 966 | 220.2 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 725 | 709 | 730 | — | 1,429 | 222.0 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 727 | 711 | 765 | — | 1,418 | 220.6 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 503 | 497 | 510 | — | 1,000 | 219.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 721 | 679 | 738 | — | 1,389 | 221.1 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 703 | 672 | 716 | — | 1,395 | 221.0 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 495 | 489 | 522 | — | 1,003 | 220.7 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 747 | 697 | 760 | — | 1,439 | 222.4 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 710 | 695 | 722 | — | 1,386 | 221.5 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.3 | 12.2 |
| console | 3.4 | 13.5 |
| screenshot #card | 40.7 | 50.3 |

#### Tasks only one side has a command for

**linux x86_64, GitHub-hosted runner**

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
