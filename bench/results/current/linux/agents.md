# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1021-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.36; commit: 91f2693; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 2.7 | 2.5 | 2.8 | — | 2.4 | 110.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.4 | 2.2 | 2.4 | — | 2.2 | 110.1 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 7.9 | 7.0 | 8.6 | 3.3× | 7.3 | 110.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 13.2 | 12.0 | 13.4 | — | 10.1 | 110.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 6.8 | 5.9 | 7.7 | 2.8× | 6.2 | 110.1 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 3.3 | 3.1 | 4.0 | 1.4× | 3.6 | 110.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 2.9 | 2.4 | 3.8 | — | 2.4 | 110.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.3 | 2.2 | 2.7 | — | 2.2 | 110.4 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 4.4 | 3.7 | 4.5 | — | 3.5 | 110.4 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 3.9 | 3.3 | 4.0 | — | 3.3 | 110.4 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 3.1 | 2.6 | 4.0 | — | 2.3 | 110.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.5 | 1.3 | 1.7 | — | 1.2 | 110.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 3.5 | 2.6 | 4.0 | — | 2.4 | 110.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 3.2 | 2.6 | 3.6 | — | 2.5 | 110.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.8 | 3.5 | 4.7 | — | 3.5 | 110.5 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 3.6 | 3.5 | 3.6 | 0.9× | 3.4 | 110.5 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.3 | 2.3 | 2.7 | 0.6× | 2.2 | 110.5 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 6.1 | 5.4 | 6.4 | 1.6× | 5.5 | 110.5 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 5.0 | 3.8 | 5.1 | — | 5.7 | 110.5 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.6 | 2.6 | 2.7 | 0.5× | 2.4 | 110.5 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 6.1 | 5.8 | 6.8 | 1.2× | 5.7 | 110.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 2.5 | 2.4 | 3.4 | — | 2.4 | 110.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 2.5 | 2.4 | 2.9 | 1.0× | 2.5 | 110.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.2 | 1.2 | 2.1 | 0.5× | 1.0 | 110.5 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 5.6 | 4.8 | 5.9 | — | 5.0 | 110.5 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 13.5 | 12.6 | 13.7 | — | 12.5 | 110.5 |
| rtk test | 7 | 118 | 125 | — | 14% | 15.6 | 14.7 | 19.3 | — | 15.4 | 110.5 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 14.8 | 13.9 | 15.7 | — | 15.6 | 110.5 |
| rtk summary | 7 | 117 | 124 | — | 57% | 25.5 | 25.4 | 26.2 | — | 25.2 | 110.5 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 9.0 | 8.8 | 9.1 | — | 8.7 | 110.5 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 13.2 | 12.1 | 13.6 | — | 24.8 | 113.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 10.3 | 9.2 | 10.7 | — | 21.4 | 113.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 23.9 | 23.1 | 26.2 | — | 39.7 | 113.1 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 64.6 | 63.8 | 65.0 | — | 63.2 | 113.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 39.8 | 37.4 | 45.5 | — | 40.3 | 113.1 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 12.4 | 11.2 | 12.9 | 1.2× | 30.3 | 113.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 3.8 | 3.5 | 4.1 | — | 3.6 | 113.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.5 | 3.4 | 3.5 | — | 3.3 | 113.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 4.4 | 3.9 | 4.7 | — | 3.8 | 113.1 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 5.3 | 4.7 | 6.2 | — | 4.8 | 113.1 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 3.5 | 3.1 | 4.8 | — | 2.6 | 113.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.3 | 1.3 | 1.4 | — | 1.1 | 113.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 4.3 | 2.6 | 4.4 | — | 2.4 | 113.3 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 3.4 | 2.7 | 3.9 | — | 2.4 | 113.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 5.1 | 4.4 | 5.7 | — | 7.0 | 114.3 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 4.7 | 4.3 | 4.9 | 0.9× | 7.0 | 114.3 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 3.5 | 3.1 | 3.7 | 0.7× | 5.7 | 114.3 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 7.7 | 7.2 | 7.9 | 1.5× | 8.8 | 114.3 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 7.5 | 6.8 | 7.7 | — | 13.9 | 114.3 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 5.1 | 4.7 | 5.3 | 0.7× | 7.4 | 114.3 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 9.7 | 8.7 | 9.9 | 1.3× | 10.9 | 114.3 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.6 | 3.1 | 3.9 | — | 4.1 | 114.3 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.2 | 3.1 | 3.3 | 0.9× | 3.8 | 114.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.8 | 1.8 | 1.9 | 0.5× | 1.9 | 114.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 7.1 | 6.8 | 7.5 | — | 6.7 | 114.3 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 18.7 | 18.6 | 18.8 | — | 17.8 | 115.0 |
| rtk test | 7 | 127 | 134 | — | 14% | 21.7 | 20.5 | 21.8 | — | 21.7 | 115.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 27.5 | 25.9 | 28.3 | — | 32.4 | 115.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 218 | 217 | 221 | — | 219 | 115.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 11.6 | 11.0 | 11.9 | — | 11.3 | 115.0 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 283 | 280 | 283 | — | 283 | 116.0 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 280 | 278 | 281 | — | 281 | 116.0 |
| raw pytest | 4 | 407 | 411 | — | 100% | 277 | 274 | 279 | — | 277 | 116.0 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 20.4 | 20.3 | 20.4 | — | 27.3 | 116.0 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 27.1 | 25.6 | 27.8 | — | 32.8 | 116.0 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 17.6 | 17.4 | 17.9 | — | 24.3 | 116.0 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 92.8 | 85.8 | 95.1 | — | 106 | 116.0 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 93.2 | 85.7 | 93.3 | — | 103 | 116.0 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 688 | 680 | 691 | — | 1,497 | 248.3 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 692 | 680 | 694 | — | 1,500 | 250.1 |
| raw tsc | 5 | 77 | 82 | — | 100% | 683 | 671 | 686 | — | 1,485 | 249.5 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 154 | 152 | 155 | — | 204 | 116.0 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 160 | 153 | 161 | — | 209 | 116.0 |
| raw eslint | 2 | 127 | 129 | — | 100% | 159 | 155 | 159 | — | 209 | 116.0 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 730 | 737 | — | 100% | 1,360 | 1,343 | 1,366 | — | 3,909 | 126.3 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,356 | 1,338 | 1,379 | — | 3,901 | 124.8 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,363 | 1,345 | 1,380 | — | 3,930 | 126.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 812 | 807 | 813 | — | 1,930 | 134.6 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 808 | 790 | 810 | — | 1,909 | 138.3 |
| rtk test npm test | 5 | 109 | 114 | — | 57% | 810 | 796 | 821 | — | 1,920 | 136.8 |
| rtk jest | 3 | 1,503 | 1,506 | — | 100% | 736 | 653 | 741 | — | 1,809 | 135.3 |
| raw npm test | 2 | 752 | 754 | — | 100% | 804 | 720 | 806 | — | 1,894 | 134.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 553 | 469 | 590 | — | 686 | 221.5 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 696 | 684 | 696 | — | 1,046 | 224.7 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 664 | 623 | 666 | — | 1,032 | 224.4 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 314 | 309 | 326 | — | 540 | 220.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 338 | 338 | 340 | — | 627 | 220.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 492 | 466 | 495 | — | 821 | 220.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 521 | 465 | 527 | — | 809 | 222.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 103 | 104 | — | 1.7 | 117.4 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 302 | 295 | 312 | — | 554 | 221.3 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 509 | 467 | 522 | — | 841 | 222.4 |
| agent-browser batch (1 call) | 34 | 154 | 188 | — | 100% | 526 | 455 | 532 | — | 849 | 222.8 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 312 | 300 | 312 | — | 562 | 220.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 531 | 478 | 543 | — | 863 | 221.3 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 518 | 458 | 527 | — | 826 | 221.1 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 325 | 304 | 330 | — | 572 | 220.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 471 | 465 | 488 | — | 792 | 221.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 504 | 455 | 513 | — | 843 | 221.5 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.1 | 6.7 |
| console | 2.3 | 7.3 |
| screenshot #card | 33.0 | 33.5 |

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
