# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.39; commit: 8fd6cee; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.6 | 3.1 | 3.7 | — | 3.2 | 110.4 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.1 | 2.9 | 3.9 | — | 3.0 | 110.4 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 11.9 | 10.7 | 12.9 | 3.9× | 10.2 | 110.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 27.2 | 23.9 | 28.9 | — | 16.6 | 110.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 10.9 | 9.5 | 11.6 | 3.6× | 8.7 | 110.4 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.0 | 5.2 | 6.4 | 2.0× | 5.6 | 110.4 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.5 | 3.0 | 4.3 | — | 3.2 | 110.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.5 | 2.8 | 4.2 | — | 2.9 | 110.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 6.8 | 6.0 | 7.0 | — | 4.9 | 110.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.2 | 5.6 | 8.1 | — | 4.4 | 110.5 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 4.7 | 4.4 | 8.2 | — | 3.2 | 110.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.8 | 1.7 | 1.8 | — | 1.5 | 110.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.9 | 4.7 | 7.9 | — | 3.6 | 110.7 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.6 | 4.7 | 7.5 | — | 3.5 | 110.7 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 5.3 | 4.4 | 5.7 | — | 4.9 | 110.7 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 4.5 | 4.3 | 4.6 | 0.8× | 4.4 | 110.7 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 3.0 | 2.9 | 3.1 | 0.6× | 2.8 | 110.7 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 9.4 | 7.9 | 9.6 | 1.8× | 7.2 | 110.7 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 5.5 | 5.1 | 7.3 | — | 7.3 | 110.7 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 3.3 | 3.3 | 4.0 | 0.6× | 3.2 | 110.7 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 9.1 | 9.0 | 11.6 | 1.7× | 7.7 | 110.7 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.8 | 3.0 | 4.5 | — | 3.5 | 110.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.2 | 2.9 | 3.3 | 0.8× | 3.1 | 110.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.5 | 1.4 | 1.7 | 0.4× | 1.3 | 110.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 8.6 | 7.8 | 9.3 | — | 6.7 | 110.7 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 15.9 | 15.6 | 16.6 | — | 15.4 | 110.7 |
| rtk test | 7 | 118 | 125 | — | 14% | 22.7 | 21.6 | 25.5 | — | 20.3 | 110.7 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 22.7 | 20.7 | 23.2 | — | 21.1 | 110.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 38.6 | 34.3 | 39.5 | — | 35.1 | 110.7 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.4 | 11.1 | 12.0 | — | 11.2 | 110.7 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 14.5 | 14.4 | 15.3 | — | 31.4 | 114.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 11.2 | 11.0 | 11.8 | — | 27.6 | 114.4 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 33.0 | 32.9 | 33.8 | — | 52.4 | 114.4 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 86.2 | 85.4 | 86.6 | — | 79.8 | 114.4 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 50.3 | 49.8 | 51.1 | — | 48.7 | 114.4 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 16.1 | 15.4 | 16.8 | 1.4× | 41.0 | 114.4 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.6 | 4.6 | 4.8 | — | 4.3 | 114.5 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.4 | 4.3 | 4.6 | — | 4.2 | 114.5 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.0 | 6.6 | 8.2 | — | 6.0 | 114.5 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.3 | 8.2 | 9.9 | — | 6.6 | 114.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.1 | 5.3 | 7.1 | — | 3.8 | 114.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.8 | 1.7 | 1.9 | — | 1.5 | 115.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.3 | 4.7 | 5.7 | — | 3.2 | 115.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.7 | 6.0 | 7.1 | — | 4.1 | 115.0 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 6.5 | 5.9 | 6.7 | — | 9.7 | 115.2 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 6.2 | 6.0 | 6.6 | 0.9× | 9.5 | 115.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 4.6 | 4.1 | 4.6 | 0.7× | 7.9 | 115.2 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 12.2 | 11.2 | 13.8 | 1.9× | 12.9 | 115.2 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 10.8 | 10.3 | 11.1 | — | 19.8 | 115.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 7.9 | 7.2 | 8.0 | 0.7× | 10.7 | 115.2 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 15.4 | 15.1 | 15.7 | 1.4× | 16.4 | 115.2 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.3 | 3.7 | 4.8 | — | 4.8 | 115.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.0 | 3.8 | 4.1 | 0.9× | 4.7 | 115.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.2 | 2.2 | 2.3 | 0.5× | 2.3 | 115.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 11.4 | 9.3 | 11.7 | — | 9.4 | 115.2 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 23.2 | 23.0 | 23.3 | — | 22.1 | 115.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 31.1 | 27.6 | 31.5 | — | 29.2 | 115.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 38.3 | 36.9 | 41.9 | — | 45.2 | 115.8 |
| rtk summary | 7 | 127 | 134 | — | 57% | 279 | 276 | 282 | — | 278 | 115.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 14.9 | 14.4 | 15.1 | — | 14.5 | 115.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 125 | 133 | — | 100% | 371 | 362 | 371 | — | 370 | 116.7 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 368 | 363 | 369 | — | 367 | 116.7 |
| raw pytest | 4 | 407 | 411 | — | 100% | 356 | 353 | 359 | — | 356 | 116.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 125 | 131 | — | 100% | 26.6 | 26.5 | 26.6 | — | 35.4 | 116.7 |
| rtk cargo test | 4 | 211 | 215 | — | 100% | 38.6 | 37.9 | 39.5 | — | 46.4 | 116.7 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 23.6 | 22.6 | 23.7 | — | 33.1 | 116.7 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 112 | 110 | 114 | — | 132 | 116.7 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 106 | 105 | 107 | — | 127 | 116.7 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 876 | 867 | 888 | — | 1,915 | 246.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 886 | 876 | 890 | — | 1,911 | 250.5 |
| raw tsc | 5 | 77 | 82 | — | 100% | 872 | 859 | 872 | — | 1,888 | 249.8 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 206 | 199 | 206 | — | 272 | 116.7 |
| rtk lint eslint | 5 | 112 | 117 | — | 100% | 211 | 200 | 214 | — | 270 | 116.7 |
| raw eslint | 2 | 127 | 129 | — | 100% | 195 | 192 | 203 | — | 258 | 116.7 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 733 | 740 | — | 100% | 1,829 | 1,800 | 1,841 | — | 5,220 | 126.1 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,800 | 1,790 | 1,825 | — | 5,198 | 125.5 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 1,813 | 1,784 | 1,830 | — | 5,220 | 125.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | — | 100% | 982 | 975 | 986 | — | 2,501 | 133.7 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 978 | 951 | 989 | — | 2,515 | 133.5 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 977 | 963 | 991 | — | 2,495 | 134.1 |
| rtk jest | 3 | 1,501 | 1,504 | — | 100% | 879 | 870 | 880 | — | 2,362 | 135.7 |
| raw npm test | 2 | 752 | 754 | — | 100% | 960 | 952 | 969 | — | 2,468 | 135.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 589 | 580 | 595 | — | 964 | 221.8 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 837 | 819 | 841 | — | 1,471 | 225.1 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 770 | 745 | 779 | — | 1,391 | 224.3 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 440 | 425 | 441 | — | 804 | 219.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 455 | 449 | 489 | — | 892 | 219.9 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 660 | 639 | 667 | — | 1,180 | 221.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 648 | 606 | 649 | — | 1,124 | 222.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 104 | 104 | — | 2.1 | 118.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 432 | 412 | 433 | — | 802 | 219.1 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 663 | 628 | 670 | — | 1,170 | 221.0 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 631 | 620 | 634 | — | 1,143 | 221.7 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 424 | 416 | 427 | — | 786 | 219.7 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 663 | 642 | 667 | — | 1,228 | 222.7 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 647 | 627 | 655 | — | 1,196 | 221.2 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 432 | 424 | 439 | — | 801 | 219.1 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 642 | 627 | 646 | — | 1,176 | 222.6 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 664 | 623 | 667 | — | 1,189 | 221.7 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.6 | 8.4 |
| console | 2.6 | 8.5 |
| screenshot #card | 32.6 | 34.1 |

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
