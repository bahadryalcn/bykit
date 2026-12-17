# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.31; commit: 80923ca; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.9 | 3.6 | 4.0 | — | 4.5 | 108.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.8 | 3.7 | 4.2 | — | 3.8 | 108.8 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 12.6 | 12.0 | 14.1 | 3.3× | 12.0 | 108.8 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 26.7 | 23.5 | 27.6 | — | 18.6 | 108.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 15.8 | 12.7 | 16.3 | 4.1× | 12.4 | 108.8 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.7 | 5.5 | 6.5 | 1.5× | 6.2 | 108.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.7 | 3.7 | 5.1 | — | 3.6 | 108.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.2 | 3.0 | 3.6 | — | 2.9 | 108.9 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.5 | 6.9 | 18.0 | — | 6.1 | 108.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 9.1 | 6.0 | 10.5 | — | 5.8 | 108.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.7 | 5.7 | 8.7 | — | 4.8 | 108.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.2 | 2.1 | 2.2 | — | 1.9 | 109.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 7.0 | 5.1 | 7.7 | — | 4.5 | 109.1 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.3 | 5.3 | 7.3 | — | 4.4 | 109.1 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 6.5 | 5.5 | 6.6 | — | 5.9 | 109.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 6.0 | 5.4 | 6.1 | 0.9× | 5.6 | 109.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 4.1 | 4.0 | 4.1 | 0.6× | 3.8 | 109.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 13.2 | 9.6 | 19.4 | 2.0× | 9.3 | 109.1 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 7.0 | 6.5 | 7.3 | — | 8.7 | 109.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 4.5 | 4.2 | 5.0 | 0.6× | 4.3 | 109.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 12.0 | 9.7 | 15.3 | 1.7× | 9.5 | 109.1 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.4 | 3.1 | 4.8 | — | 3.9 | 109.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.4 | 3.1 | 3.6 | 0.8× | 3.4 | 109.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.7 | 1.6 | 1.8 | 0.4× | 1.5 | 109.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 9.8 | 8.6 | 10.1 | — | 8.1 | 109.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 15.0 | 14.7 | 15.0 | — | 14.4 | 109.1 |
| rtk test | 7 | 118 | 125 | — | 14% | 24.3 | 20.9 | 26.0 | — | 20.3 | 109.1 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 23.3 | 21.2 | 32.8 | — | 22.2 | 109.1 |
| rtk summary | 7 | 117 | 124 | — | 57% | 33.4 | 31.9 | 36.0 | — | 31.2 | 109.1 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.0 | 10.8 | 11.3 | — | 10.8 | 109.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 18.8 | 17.8 | 18.9 | — | 40.0 | 111.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 13.6 | 13.4 | 14.0 | — | 35.8 | 111.8 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 46.5 | 34.2 | 51.7 | — | 63.9 | 111.8 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 101 | 100 | 162 | — | 99.2 | 111.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 71.8 | 70.9 | 85.5 | — | 70.2 | 111.8 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 17.8 | 16.4 | 18.4 | 1.3× | 49.4 | 111.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.9 | 4.6 | 4.9 | — | 4.5 | 111.8 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.5 | 4.3 | 4.5 | — | 4.2 | 111.8 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.3 | 8.0 | 21.4 | — | 7.2 | 111.8 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.4 | 8.3 | 10.0 | — | 7.8 | 111.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.9 | 6.7 | 16.2 | — | 5.3 | 111.8 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.2 | 2.1 | 2.2 | — | 1.9 | 111.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.9 | 5.0 | 6.8 | — | 4.4 | 111.8 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.5 | 5.8 | 8.6 | — | 4.7 | 111.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 9.1 | 8.3 | 9.3 | — | 14.8 | 113.8 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 9.1 | 8.3 | 9.2 | 1.0× | 14.7 | 113.8 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 7.1 | 6.2 | 7.5 | 0.8× | 12.8 | 113.8 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 14.8 | 14.1 | 15.6 | 1.6× | 19.3 | 113.8 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 13.5 | 13.2 | 14.4 | — | 26.9 | 113.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 10.1 | 9.3 | 10.2 | 0.8× | 15.7 | 113.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 48.6 | 18.4 | 60.0 | 3.6× | 23.4 | 113.8 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 5.2 | 4.8 | 5.4 | — | 5.7 | 113.8 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.8 | 4.6 | 5.0 | 0.9× | 5.5 | 113.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.9 | 2.7 | 3.0 | 0.6× | 2.9 | 113.8 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 12.4 | 11.8 | 12.9 | — | 11.8 | 113.8 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 21.9 | 21.8 | 22.0 | — | 21.0 | 113.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 31.3 | 28.2 | 36.7 | — | 30.7 | 113.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 73.8 | 34.9 | 89.2 | — | 45.4 | 113.8 |
| rtk summary | 7 | 127 | 134 | — | 57% | 322 | 244 | 379 | — | 243 | 113.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 14.5 | 14.2 | 14.7 | — | 14.2 | 113.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 125 | 133 | — | 100% | 348 | 339 | 351 | — | 353 | 114.5 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 360 | 347 | 364 | — | 351 | 114.5 |
| raw pytest | 4 | 406 | 410 | — | 100% | 352 | 344 | 355 | — | 353 | 114.5 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 28.6 | 27.7 | 28.7 | — | 37.5 | 114.5 |
| rtk cargo test | 4 | 211 | 215 | — | 100% | 43.9 | 39.8 | 114 | — | 50.9 | 114.5 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 24.9 | 24.5 | 24.9 | — | 35.4 | 114.5 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 829 | 820 | 835 | — | 1,675 | 247.2 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 827 | 802 | 858 | — | 1,649 | 247.9 |
| raw tsc | 5 | 77 | 82 | — | 100% | 808 | 796 | 821 | — | 1,635 | 249.5 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 190 | 180 | 193 | — | 243 | 114.5 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 208 | 190 | 222 | — | 242 | 114.5 |
| raw eslint | 2 | 124 | 126 | — | 100% | 186 | 174 | 188 | — | 237 | 114.5 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 727 | 734 | — | 100% | 1,661 | 1,647 | 1,671 | — | 4,773 | 126.2 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 1,715 | 1,603 | 1,745 | — | 4,737 | 122.9 |
| raw vitest | 3 | 1,407 | 1,410 | — | 100% | 1,653 | 1,605 | 1,680 | — | 4,750 | 125.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 939 | 915 | 948 | — | 2,313 | 134.9 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 927 | 916 | 965 | — | 2,312 | 133.6 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 938 | 889 | 1,014 | — | 2,310 | 133.5 |
| rtk jest | 3 | 1,501 | 1,504 | — | 100% | 842 | 806 | 845 | — | 2,202 | 134.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 918 | 914 | 921 | — | 2,330 | 136.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 796 | 707 | 902 | — | 982 | 225.1 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 826 | 801 | 870 | — | 1,429 | 227.4 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 792 | 754 | 843 | — | 1,404 | 227.4 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 437 | 408 | 462 | — | 801 | 223.0 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 491 | 486 | 529 | — | 907 | 223.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 699 | 628 | 753 | — | 1,216 | 226.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 638 | 611 | 664 | — | 1,177 | 225.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 104 | 105 | — | 2.5 | 115.9 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 449 | 442 | 459 | — | 810 | 223.5 |
| agent-browser (4 calls) | 32 | 154 | 186 | — | 100% | 679 | 617 | 698 | — | 1,226 | 225.5 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 652 | 639 | 742 | — | 1,203 | 225.3 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 466 | 445 | 528 | — | 845 | 222.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 676 | 662 | 688 | — | 1,270 | 226.0 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 653 | 646 | 677 | — | 1,244 | 224.3 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 468 | 451 | 517 | — | 840 | 223.7 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 668 | 664 | 685 | — | 1,246 | 226.4 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 706 | 656 | 713 | — | 1,173 | 226.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.8 | 9.9 |
| console | 3.0 | 11.3 |
| screenshot #card | 32.3 | 48.8 |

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
