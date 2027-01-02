# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.40; commit: e5552e8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.112
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 4.1 | 4.0 | 4.3 | — | 3.9 | 110.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.6 | 3.5 | 3.9 | — | 3.5 | 110.2 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 12.1 | 10.8 | 16.5 | 3.3× | 11.3 | 110.2 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 22.8 | 21.4 | 23.6 | — | 17.3 | 110.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 13.0 | 11.3 | 13.5 | 3.6× | 11.2 | 110.2 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.1 | 5.1 | 6.3 | 1.7× | 6.0 | 110.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.3 | 3.1 | 3.3 | — | 3.0 | 110.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.9 | 2.7 | 3.0 | — | 2.7 | 110.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 6.7 | 6.1 | 7.0 | — | 5.2 | 110.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 6.6 | 5.9 | 7.3 | — | 5.2 | 110.5 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 4.9 | 4.3 | 5.3 | — | 3.3 | 110.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.0 | 1.9 | 2.2 | — | 1.8 | 110.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.1 | 4.7 | 5.4 | — | 3.7 | 110.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.0 | 4.3 | 5.5 | — | 3.9 | 110.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 4.7 | 4.4 | 4.7 | — | 4.5 | 110.5 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 4.4 | 4.4 | 4.5 | 0.9× | 4.3 | 110.5 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.9 | 2.8 | 2.9 | 0.6× | 2.7 | 110.5 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 8.5 | 8.2 | 9.4 | 1.8× | 7.4 | 110.5 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 5.8 | 5.0 | 5.8 | — | 7.2 | 110.5 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 3.4 | 3.3 | 3.5 | 0.6× | 3.1 | 110.5 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 9.3 | 9.0 | 9.5 | 1.6× | 7.8 | 110.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.6 | 3.3 | 3.6 | — | 3.5 | 110.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.3 | 3.2 | 3.5 | 0.9× | 3.4 | 110.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.6 | 1.6 | 1.7 | 0.5× | 1.4 | 110.5 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 8.9 | 8.6 | 10.6 | — | 7.6 | 110.5 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 126 | 134 | — | 100% | 15.3 | 15.2 | 15.3 | — | 14.8 | 110.5 |
| rtk test | 7 | 118 | 125 | — | 14% | 20.3 | 19.2 | 28.2 | — | 18.5 | 110.5 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 20.4 | 19.3 | 21.2 | — | 21.1 | 110.5 |
| rtk summary | 7 | 117 | 124 | — | 57% | 31.2 | 30.3 | 31.9 | — | 29.8 | 110.5 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 10.9 | 10.7 | 11.0 | — | 10.6 | 110.5 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 15.4 | 15.1 | 16.4 | — | 36.9 | 113.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 12.8 | 12.4 | 13.3 | — | 33.7 | 113.3 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 62.0 | 32.8 | 118 | — | 62.5 | 113.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 137 | 97.1 | 177 | — | 97.4 | 113.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 74.7 | 68.6 | 151 | — | 70.2 | 113.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 16.9 | 16.0 | 17.5 | 1.3× | 47.9 | 113.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.7 | 4.6 | 4.8 | — | 4.5 | 113.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.3 | 4.3 | 4.3 | — | 4.1 | 113.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 7.3 | 6.5 | 15.6 | — | 6.0 | 113.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 7.7 | 7.4 | 8.8 | — | 6.6 | 113.3 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.3 | 5.8 | 6.7 | — | 4.8 | 113.3 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.1 | 2.0 | 2.1 | — | 1.8 | 113.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.4 | 5.0 | 5.6 | — | 3.9 | 113.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.2 | 4.7 | 5.5 | — | 3.8 | 113.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 8.1 | 6.6 | 9.3 | — | 12.7 | 114.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 7.4 | 6.7 | 8.2 | 0.9× | 12.3 | 114.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 5.6 | 5.0 | 5.8 | 0.7× | 10.2 | 114.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 13.4 | 12.2 | 14.0 | 1.7× | 16.1 | 114.5 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 14.4 | 12.4 | 14.9 | — | 25.3 | 114.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 9.1 | 8.5 | 10.6 | 0.6× | 14.1 | 114.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 17.3 | 16.8 | 19.0 | 1.2× | 20.7 | 114.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.7 | 4.0 | 5.2 | — | 5.4 | 114.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.1 | 4.0 | 4.3 | 0.9× | 4.9 | 114.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.4 | 2.3 | 2.4 | 0.5× | 2.5 | 114.5 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 11.9 | 10.6 | 17.5 | — | 10.2 | 114.5 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 136 | 144 | — | 100% | 21.2 | 21.1 | 21.2 | — | 20.4 | 114.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 27.2 | 26.4 | 28.5 | — | 27.4 | 114.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 37.6 | 36.2 | 39.8 | — | 43.8 | 114.8 |
| rtk summary | 7 | 127 | 134 | — | 57% | 243 | 236 | 245 | — | 241 | 114.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 13.8 | 13.7 | 14.0 | — | 14.2 | 114.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 116 | 124 | — | 100% | 326 | 321 | 328 | — | 328 | 115.7 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 325 | 322 | 327 | — | 326 | 115.7 |
| raw pytest | 4 | 407 | 411 | — | 100% | 315 | 313 | 323 | — | 317 | 115.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 119 | 125 | — | 100% | 26.3 | 26.2 | 27.3 | — | 35.8 | 115.7 |
| rtk cargo test | 4 | 217 | 221 | — | 100% | 37.9 | 36.3 | 39.8 | — | 47.6 | 115.7 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 23.4 | 22.4 | 23.4 | — | 34.0 | 115.7 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 96.2 | 93.1 | 96.8 | — | 113 | 115.7 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 95.0 | 90.0 | 95.9 | — | 108 | 115.7 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 788 | 779 | 810 | — | 1,595 | 245.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 793 | 765 | 793 | — | 1,578 | 248.5 |
| raw tsc | 5 | 77 | 82 | — | 100% | 772 | 764 | 777 | — | 1,569 | 246.8 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 174 | 167 | 175 | — | 224 | 115.7 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 184 | 176 | 186 | — | 227 | 115.7 |
| raw eslint | 2 | 127 | 129 | — | 100% | 169 | 167 | 169 | — | 215 | 115.7 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 723 | 730 | — | 100% | 1,559 | 1,550 | 1,564 | — | 4,429 | 126.3 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,552 | 1,533 | 1,572 | — | 4,424 | 125.5 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,539 | 1,531 | 1,551 | — | 4,422 | 126.0 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 157 | 163 | — | 100% | 891 | 874 | 895 | — | 2,183 | 136.4 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 881 | 873 | 888 | — | 2,159 | 137.7 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 882 | 855 | 890 | — | 2,169 | 137.6 |
| rtk jest | 3 | 1,505 | 1,508 | — | 100% | 795 | 791 | 795 | — | 2,052 | 136.8 |
| raw npm test | 2 | 752 | 754 | — | 100% | 879 | 843 | 888 | — | 2,134 | 138.3 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 678 | 554 | 694 | — | 876 | 222.2 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 772 | 759 | 790 | — | 1,303 | 224.5 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 758 | 683 | 763 | — | 1,249 | 224.3 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 407 | 388 | 433 | — | 703 | 219.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 565 | 462 | 608 | — | 808 | 221.4 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 622 | 595 | 687 | — | 1,091 | 222.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 593 | 570 | 605 | — | 1,032 | 222.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 104 | 104 | — | 2.4 | 117.4 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 418 | 385 | 519 | — | 686 | 220.6 |
| agent-browser (4 calls) | 32 | 153 | 185 | — | 100% | 619 | 567 | 676 | — | 1,079 | 224.1 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 589 | 581 | 672 | — | 986 | 222.3 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 396 | 382 | 399 | — | 704 | 221.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 620 | 599 | 626 | — | 1,111 | 222.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 598 | 570 | 613 | — | 1,079 | 222.9 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 410 | 389 | 412 | — | 728 | 221.6 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 609 | 587 | 656 | — | 1,087 | 222.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 598 | 580 | 612 | — | 1,074 | 222.7 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.4 | 7.8 |
| console | 2.6 | 8.0 |
| screenshot #card | 32.7 | 33.8 |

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
