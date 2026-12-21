# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: e0a11dc; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.4 | 3.2 | 3.5 | — | 3.9 | 110.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.0 | 2.8 | 3.0 | — | 2.7 | 110.1 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 13.1 | 11.9 | 13.4 | 4.4× | 10.9 | 110.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 25.2 | 23.6 | 25.5 | — | 16.0 | 110.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 10.6 | 9.5 | 11.3 | 3.5× | 8.8 | 110.1 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.4 | 5.1 | 6.7 | 2.2× | 5.8 | 110.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.3 | 3.1 | 3.5 | — | 3.1 | 110.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.9 | 2.9 | 3.0 | — | 2.7 | 110.4 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 6.6 | 5.5 | 8.0 | — | 4.9 | 110.4 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.2 | 5.3 | 8.3 | — | 5.2 | 110.4 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 5.5 | 4.4 | 6.1 | — | 3.5 | 110.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.6 | 2.0 | — | 1.6 | 110.4 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.2 | 4.4 | 6.9 | — | 3.8 | 110.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.7 | 5.3 | 7.1 | — | 3.7 | 110.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 5.4 | 4.2 | 6.2 | — | 4.8 | 110.4 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 4.5 | 4.2 | 4.7 | 0.8× | 4.3 | 110.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 3.0 | 2.9 | 3.1 | 0.6× | 2.7 | 110.4 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 9.6 | 7.8 | 9.9 | 1.8× | 7.8 | 110.4 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 6.5 | 5.0 | 6.7 | — | 7.4 | 110.4 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 3.3 | 3.2 | 5.6 | 0.5× | 3.4 | 110.4 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 9.3 | 8.2 | 10.3 | 1.4× | 7.9 | 110.4 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.9 | 3.2 | 4.5 | — | 3.4 | 110.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.3 | 3.0 | 3.5 | 0.8× | 3.2 | 110.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.6 | 1.4 | 2.0 | 0.4× | 1.3 | 110.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 9.4 | 8.0 | 10.2 | — | 7.3 | 110.4 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 16.8 | 15.7 | 16.9 | — | 15.8 | 110.4 |
| rtk test | 7 | 118 | 125 | — | 14% | 23.5 | 21.6 | 28.3 | — | 22.5 | 110.4 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 22.3 | 19.9 | 25.1 | — | 22.7 | 110.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 36.6 | 34.8 | 37.8 | — | 35.3 | 110.4 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.6 | 11.0 | 12.2 | — | 11.4 | 110.4 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 18.3 | 17.4 | 18.7 | — | 35.6 | 114.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 12.9 | 11.6 | 13.3 | — | 29.1 | 114.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 35.7 | 34.5 | 36.8 | — | 57.2 | 114.1 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 87.5 | 85.6 | 87.6 | — | 82.8 | 114.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 57.6 | 52.7 | 60.9 | — | 54.9 | 114.1 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 17.2 | 16.2 | 19.6 | 1.3× | 42.7 | 114.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.7 | 4.3 | 4.8 | — | 4.4 | 114.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.6 | 4.3 | 5.1 | — | 4.3 | 114.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 7.5 | 6.9 | 8.4 | — | 5.5 | 114.1 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.3 | 7.4 | 10.3 | — | 6.4 | 114.1 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.3 | 5.6 | 7.6 | — | 4.3 | 114.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.8 | 2.0 | — | 1.6 | 114.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.0 | 4.5 | 6.3 | — | 3.7 | 114.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.5 | 5.1 | 7.2 | — | 4.2 | 114.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 7.8 | 5.7 | 8.1 | — | 9.9 | 114.7 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 6.3 | 6.0 | 7.0 | 0.8× | 9.3 | 114.7 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 4.3 | 4.1 | 4.8 | 0.5× | 7.5 | 114.7 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 11.8 | 10.7 | 13.1 | 1.5× | 13.0 | 114.7 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 13.1 | 10.4 | 14.3 | — | 21.2 | 114.7 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 7.2 | 7.0 | 8.4 | 0.6× | 10.7 | 114.7 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 15.3 | 13.0 | 16.2 | 1.2× | 16.5 | 114.7 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.9 | 3.8 | 6.0 | — | 5.2 | 114.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.9 | 3.8 | 4.0 | 0.8× | 4.7 | 114.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.2 | 2.2 | 2.4 | 0.5× | 2.3 | 114.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 11.5 | 9.4 | 12.0 | — | 9.3 | 114.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 23.1 | 22.8 | 23.2 | — | 22.4 | 115.2 |
| rtk test | 7 | 127 | 134 | — | 14% | 34.1 | 29.5 | 37.3 | — | 33.3 | 115.2 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 39.6 | 38.0 | 41.9 | — | 46.0 | 115.2 |
| rtk summary | 7 | 127 | 134 | — | 57% | 275 | 270 | 276 | — | 272 | 115.2 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.3 | 15.1 | 15.3 | — | 14.8 | 115.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 369 | 367 | 371 | — | 373 | 115.7 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 369 | 368 | 372 | — | 372 | 115.7 |
| raw pytest | 4 | 406 | 410 | — | 100% | 361 | 361 | 362 | — | 363 | 115.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 124 | 130 | — | 100% | 27.7 | 27.0 | 27.7 | — | 36.1 | 115.7 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 41.5 | 38.7 | 43.5 | — | 48.3 | 115.7 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 24.2 | 23.5 | 24.6 | — | 33.2 | 115.7 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 123 | 114 | 132 | — | 146 | 115.7 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 115 | 110 | 116 | — | 136 | 115.7 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 924 | 916 | 941 | — | 1,981 | 248.5 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 927 | 912 | 939 | — | 1,990 | 247.0 |
| raw tsc | 5 | 77 | 82 | — | 100% | 917 | 912 | 934 | — | 1,951 | 244.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 208 | 199 | 212 | — | 277 | 115.7 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 217 | 205 | 219 | — | 283 | 115.7 |
| raw eslint | 2 | 124 | 126 | — | 100% | 200 | 196 | 201 | — | 264 | 115.7 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 726 | 733 | — | 100% | 1,846 | 1,823 | 1,849 | — | 5,292 | 126.5 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 1,840 | 1,835 | 1,848 | — | 5,315 | 125.2 |
| raw vitest | 3 | 1,409 | 1,412 | — | 100% | 1,842 | 1,821 | 1,872 | — | 5,321 | 124.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 162 | 168 | — | 100% | 1,013 | 1,004 | 1,069 | — | 2,566 | 134.0 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 983 | 975 | 990 | — | 2,568 | 134.1 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 987 | 980 | 990 | — | 2,550 | 134.7 |
| rtk jest | 3 | 1,501 | 1,504 | — | 100% | 894 | 889 | 896 | — | 2,443 | 135.3 |
| raw npm test | 2 | 752 | 754 | — | 100% | 982 | 967 | 989 | — | 2,545 | 134.9 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 718 | 706 | 752 | — | 1,064 | 221.7 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 865 | 815 | 867 | — | 1,564 | 223.7 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 830 | 816 | 833 | — | 1,536 | 224.5 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 456 | 445 | 470 | — | 878 | 220.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 531 | 507 | 534 | — | 936 | 219.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 688 | 675 | 696 | — | 1,267 | 222.3 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 680 | 651 | 686 | — | 1,263 | 222.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 2.5 | 117.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 458 | 448 | 459 | — | 865 | 219.5 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 675 | 665 | 680 | — | 1,263 | 222.8 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 655 | 637 | 662 | — | 1,212 | 222.9 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 444 | 432 | 452 | — | 838 | 219.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 674 | 645 | 678 | — | 1,263 | 221.1 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 652 | 630 | 658 | — | 1,226 | 221.6 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 459 | 441 | 464 | — | 862 | 221.1 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 684 | 652 | 689 | — | 1,281 | 222.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 679 | 669 | 682 | — | 1,273 | 222.6 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 2.9 | 8.4 |
| console | 2.2 | 9.1 |
| screenshot #card | 33.8 | 50.3 |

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
