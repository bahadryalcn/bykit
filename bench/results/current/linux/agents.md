# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.38; commit: 82f0759; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 4.2 | 4.1 | 4.3 | — | 4.0 | 110.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.8 | 3.6 | 4.0 | — | 3.6 | 110.2 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 13.1 | 11.1 | 13.3 | 3.5× | 11.3 | 110.2 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 22.0 | 20.9 | 22.8 | — | 15.6 | 110.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 12.8 | 11.9 | 13.8 | 3.4× | 11.3 | 110.2 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.8 | 5.4 | 6.3 | 1.5× | 5.7 | 110.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.4 | 3.1 | 3.7 | — | 3.2 | 110.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.0 | 2.8 | 3.2 | — | 2.7 | 110.6 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.2 | 5.7 | 7.7 | — | 5.7 | 110.6 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.4 | 7.0 | 8.0 | — | 5.7 | 110.6 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.2 | 4.7 | 6.5 | — | 4.1 | 110.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.5 | 2.1 | 3.4 | — | 2.0 | 110.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.6 | 4.9 | 6.1 | — | 4.1 | 110.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.2 | 5.0 | 6.9 | — | 4.3 | 110.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 5.8 | 5.1 | 5.9 | — | 5.4 | 110.6 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 5.2 | 4.8 | 5.4 | 0.9× | 5.0 | 110.6 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 3.5 | 3.2 | 3.6 | 0.6× | 3.2 | 110.6 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 9.8 | 8.6 | 10.9 | 1.7× | 7.9 | 110.6 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 7.1 | 5.7 | 7.1 | — | 8.5 | 110.6 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 4.0 | 3.8 | 4.4 | 0.6× | 3.8 | 110.6 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 9.7 | 9.2 | 10.7 | 1.4× | 8.3 | 110.6 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.2 | 3.6 | 4.4 | — | 3.9 | 110.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.8 | 3.4 | 4.0 | 0.9× | 3.7 | 110.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.8 | 1.6 | 1.9 | 0.4× | 1.5 | 110.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 10.3 | 8.4 | 10.7 | — | 8.0 | 110.7 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 14.1 | 12.9 | 14.3 | — | 13.1 | 110.7 |
| rtk test | 7 | 118 | 125 | — | 14% | 18.7 | 17.6 | 20.6 | — | 17.5 | 110.7 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 20.3 | 18.1 | 20.6 | — | 19.4 | 110.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 27.9 | 26.8 | 28.8 | — | 27.0 | 110.7 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 9.3 | 9.1 | 9.5 | — | 9.1 | 110.7 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 14.6 | 13.6 | 15.0 | — | 32.4 | 114.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 12.8 | 11.6 | 13.0 | — | 30.0 | 114.3 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 30.7 | 29.5 | 31.0 | — | 52.0 | 114.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 81.7 | 78.7 | 82.9 | — | 78.1 | 114.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 59.2 | 57.5 | 59.5 | — | 58.2 | 114.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 16.5 | 13.8 | 16.8 | 1.3× | 39.9 | 114.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.2 | 4.1 | 4.2 | — | 3.9 | 114.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.9 | 3.7 | 4.1 | — | 3.7 | 114.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 7.3 | 6.5 | 7.8 | — | 5.9 | 114.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 8.0 | 7.6 | 8.4 | — | 6.8 | 114.3 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 5.6 | 4.8 | 6.3 | — | 4.1 | 114.3 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.2 | 2.1 | 2.3 | — | 1.9 | 114.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.6 | 5.0 | 7.6 | — | 4.3 | 114.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.0 | 4.9 | 6.5 | — | 4.5 | 114.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 8.0 | 6.7 | 9.3 | — | 13.1 | 114.7 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 7.5 | 6.7 | 7.9 | 0.9× | 12.7 | 114.7 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 5.9 | 5.2 | 6.1 | 0.7× | 10.6 | 114.7 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 13.5 | 12.4 | 14.3 | 1.7× | 16.7 | 114.7 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 12.4 | 10.4 | 12.9 | — | 22.9 | 114.7 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 8.4 | 7.7 | 8.9 | 0.7× | 13.0 | 114.7 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 16.2 | 14.9 | 16.7 | 1.3× | 19.2 | 114.7 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.8 | 4.0 | 5.0 | — | 5.3 | 114.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.4 | 3.9 | 4.7 | 0.9× | 5.0 | 114.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.4 | 2.2 | 2.5 | 0.5× | 2.5 | 114.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 11.1 | 10.5 | 11.4 | — | 10.2 | 114.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 18.0 | 17.0 | 18.4 | — | 17.1 | 115.1 |
| rtk test | 7 | 127 | 134 | — | 14% | 25.0 | 22.7 | 25.2 | — | 24.5 | 115.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 31.5 | 29.1 | 33.6 | — | 38.6 | 115.1 |
| rtk summary | 7 | 127 | 134 | — | 57% | 193 | 185 | 197 | — | 194 | 115.1 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 11.2 | 10.8 | 11.3 | — | 11.1 | 115.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 121 | 129 | — | 100% | 260 | 254 | 264 | — | 261 | 116.1 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 265 | 263 | 271 | — | 267 | 116.1 |
| raw pytest | 4 | 407 | 411 | — | 100% | 257 | 244 | 259 | — | 254 | 116.1 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 24.4 | 23.5 | 25.2 | — | 31.6 | 116.1 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 35.7 | 34.5 | 36.0 | — | 42.1 | 116.1 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 20.8 | 20.4 | 21.2 | — | 28.8 | 116.1 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 91.3 | 86.8 | 92.8 | — | 114 | 116.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 83.7 | 80.3 | 86.1 | — | 96.1 | 116.1 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 668 | 649 | 670 | — | 1,393 | 244.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 674 | 651 | 687 | — | 1,415 | 246.5 |
| raw tsc | 5 | 77 | 82 | — | 100% | 643 | 642 | 649 | — | 1,367 | 248.0 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 148 | 146 | 151 | — | 196 | 116.1 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 153 | 150 | 154 | — | 196 | 116.1 |
| raw eslint | 2 | 127 | 129 | — | 100% | 147 | 143 | 148 | — | 192 | 116.1 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 730 | 737 | — | 100% | 1,409 | 1,346 | 1,410 | — | 3,982 | 126.4 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,359 | 1,313 | 1,409 | — | 3,922 | 123.7 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,367 | 1,339 | 1,376 | — | 3,954 | 124.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 162 | 168 | — | 100% | 795 | 696 | 801 | — | 1,860 | 133.5 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 799 | 712 | 803 | — | 1,868 | 134.3 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 779 | 690 | 787 | — | 1,873 | 132.0 |
| rtk jest | 3 | 1,502 | 1,505 | — | 100% | 716 | 644 | 725 | — | 1,756 | 134.5 |
| raw npm test | 2 | 752 | 754 | — | 100% | 753 | 705 | 769 | — | 1,827 | 132.8 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 660 | 615 | 664 | — | 828 | 222.3 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 772 | 743 | 773 | — | 1,249 | 223.9 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 725 | 711 | 731 | — | 1,226 | 224.1 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 365 | 352 | 369 | — | 618 | 219.3 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 399 | 389 | 402 | — | 735 | 220.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 595 | 570 | 612 | — | 1,025 | 223.2 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 571 | 565 | 596 | — | 1,007 | 222.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 104 | 104 | — | 2.3 | 117.4 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 377 | 341 | 380 | — | 656 | 219.6 |
| agent-browser (4 calls) | 32 | 153 | 185 | — | 100% | 539 | 511 | 540 | — | 923 | 221.1 |
| agent-browser batch (1 call) | 34 | 160 | 194 | — | 100% | 541 | 531 | 572 | — | 927 | 220.5 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 353 | 345 | 357 | — | 646 | 219.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 573 | 540 | 578 | — | 995 | 221.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 573 | 537 | 578 | — | 984 | 221.6 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 380 | 361 | 381 | — | 640 | 219.2 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 603 | 552 | 604 | — | 1,050 | 222.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 548 | 533 | 556 | — | 939 | 220.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.2 | 7.3 |
| console | 2.5 | 8.0 |
| screenshot #card | 32.5 | 34.0 |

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
