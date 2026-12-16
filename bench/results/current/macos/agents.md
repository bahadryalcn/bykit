# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.30; commit: 11015bf; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 10.5 | 9.0 | 12.5 | — | 12.6 | 5.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 11.8 | 9.4 | 14.1 | — | 9.8 | 5.5 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 27.4 | 26.0 | 35.3 | 2.3× | 20.0 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 41.0 | 37.4 | 47.4 | — | 37.4 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 29.6 | 28.9 | 32.8 | 2.5× | 27.9 | 12.1 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 18.4 | 15.4 | 18.8 | 1.6× | 9.4 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 6.4 | 5.8 | 6.8 | — | 4.7 | 5.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.0 | 6.0 | 8.3 | — | 5.3 | 5.4 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 10.5 | 9.0 | 13.8 | — | 8.4 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 11.4 | 9.3 | 12.5 | — | 8.4 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 9.9 | 8.5 | 11.6 | — | 7.6 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.7 | 5.2 | 5.8 | — | 3.7 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.2 | 8.8 | 10.0 | — | 7.3 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.4 | 9.0 | 9.9 | — | 7.0 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 16.1 | 15.3 | 17.9 | — | 14.5 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 18.0 | 16.2 | 19.9 | 1.1× | 15.8 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 13.6 | 11.5 | 15.6 | 0.8× | 11.6 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 19.7 | 18.2 | 20.0 | 1.2× | 17.2 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 17.2 | 16.6 | 18.2 | — | 22.7 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.5 | 12.0 | 13.1 | 0.7× | 10.8 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 20.9 | 18.5 | 21.3 | 1.2× | 17.7 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 13.3 | 13.0 | 14.3 | — | 11.7 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 13.5 | 12.8 | 13.8 | 1.0× | 11.6 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.7 | 8.3 | 10.5 | 0.7× | 7.4 | 7.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 23.3 | 21.9 | 25.0 | — | 20.9 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 32.3 | 28.7 | 40.7 | — | 26.7 | 12.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 34.1 | 30.3 | 34.7 | — | 29.5 | 12.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 33.8 | 29.6 | 37.3 | — | 32.1 | 12.8 |
| rtk summary | 7 | 117 | 124 | — | 57% | 48.6 | 45.2 | 50.3 | — | 45.0 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 23.4 | 21.5 | 25.5 | — | 20.6 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 58.3 | 37.8 | 69.1 | — | 113 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 63.0 | 46.3 | 64.9 | — | 95.1 | 6.5 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 63.3 | 51.2 | 76.7 | — | 106 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 266 | 218 | 284 | — | 262 | 17.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 224 | 195 | 248 | — | 230 | 13.4 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 46.6 | 43.0 | 64.5 | 0.7× | 90.3 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 8.9 | 6.5 | 9.1 | — | 6.3 | 6.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 8.6 | 6.6 | 10.3 | — | 6.4 | 6.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 10.4 | 8.1 | 12.4 | — | 8.4 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 11.8 | 8.6 | 14.9 | — | 8.8 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 9.9 | 7.7 | 12.5 | — | 8.0 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 4.5 | 4.3 | 4.5 | — | 3.0 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 7.5 | 7.4 | 8.0 | — | 5.9 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 7.6 | 7.3 | 7.7 | — | 5.7 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 18.5 | 16.0 | 22.3 | — | 23.0 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 20.0 | 16.9 | 21.6 | 1.1× | 23.3 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 15.8 | 12.9 | 16.1 | 0.9× | 19.6 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 23.5 | 18.9 | 25.8 | 1.3× | 27.1 | 11.0 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 23.6 | 23.3 | 25.7 | — | 43.2 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 17.3 | 16.9 | 17.9 | 0.7× | 21.4 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 23.1 | 22.9 | 25.3 | 1.0× | 27.4 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.9 | 11.8 | 13.1 | — | 11.4 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.4 | 12.0 | 13.5 | 1.0× | 11.6 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.6 | 8.3 | 8.9 | 0.7× | 7.2 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 22.2 | 20.2 | 22.7 | — | 19.7 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 41.4 | 30.7 | 46.6 | — | 33.9 | 12.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 40.6 | 32.3 | 47.3 | — | 38.6 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 46.0 | 36.1 | 48.9 | — | 47.7 | 13.9 |
| rtk summary | 7 | 127 | 134 | — | 57% | 289 | 280 | 302 | — | 288 | 13.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 31.0 | 26.4 | 32.7 | — | 26.4 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 147 | 155 | — | 100% | 360 | 341 | 378 | — | 352 | 36.7 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 373 | 356 | 396 | — | 374 | 36.6 |
| raw pytest | 4 | 431 | 435 | — | 100% | 349 | 321 | 351 | — | 339 | 36.3 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 149 | 155 | — | 100% | 53.9 | 52.0 | 54.5 | — | 57.2 | 20.7 |
| rtk cargo test | 4 | 211 | 215 | — | 100% | 58.6 | 54.9 | 60.3 | — | 65.3 | 20.6 |
| raw cargo test | 2 | 3,036 | 3,038 | — | 100% | 46.8 | 43.3 | 46.9 | — | 48.2 | 20.6 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 856 | 649 | 957 | — | 1,636 | 250.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 739 | 634 | 778 | — | 1,566 | 258.0 |
| raw tsc | 5 | 77 | 82 | — | 100% | 663 | 622 | 812 | — | 1,576 | 258.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 230 | 195 | 239 | — | 276 | 79.0 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 203 | 189 | 204 | — | 258 | 78.4 |
| raw eslint | 2 | 196 | 198 | — | 100% | 190 | 183 | 191 | — | 251 | 79.0 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 793 | 800 | — | 100% | 1,772 | 1,728 | 1,773 | — | 3,807 | 104.3 |
| rtk vitest ¹ | 5 | 65 | 70 | — | 0% | 1,946 | 1,702 | 2,019 | — | 4,084 | 102.2 |
| raw vitest | 3 | 1,505 | 1,508 | — | 100% | 1,810 | 1,696 | 1,837 | — | 3,854 | 103.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 914 | 732 | 929 | — | 1,594 | 126.1 |
| rtk npm test | 4 | 735 | 739 | — | 100% | 955 | 862 | 1,126 | — | 1,690 | 123.3 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 897 | 701 | 904 | — | 1,529 | 126.1 |
| rtk jest | 3 | 1,575 | 1,578 | — | 100% | 759 | 594 | 762 | — | 1,316 | 126.1 |
| raw npm test | 2 | 752 | 754 | — | 100% | 868 | 724 | 869 | — | 1,431 | 125.8 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 154 | 196 | — | 4/4 PNGs | 2,112 | 1,816 | 2,341 | — | 2,090 | 192.2 |
| agent-browser (12 calls) ¹ | 113 | 228 | 341 | — | 4/4 PNGs | 2,903 | 2,306 | 2,920 | — | 2,590 | 191.3 |
| agent-browser batch (1 call) | 119 | 228 | 347 | — | 4/4 PNGs | 2,719 | 2,487 | 2,730 | — | 2,438 | 191.6 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,126 | 1,043 | 1,131 | — | 1,655 | 191.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,413 | 1,317 | 1,663 | — | 1,921 | 189.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,817 | 1,680 | 1,936 | — | 2,368 | 192.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,810 | 1,642 | 1,911 | — | 2,262 | 191.2 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 251 | 185 | 253 | — | 14.1 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,154 | 919 | 1,192 | — | 1,616 | 190.2 |
| agent-browser (4 calls) | 32 | 153 | 185 | — | 100% | 1,692 | 1,577 | 1,701 | — | 2,163 | 190.6 |
| agent-browser batch (1 call) | 34 | 160 | 194 | — | 100% | 1,858 | 1,811 | 1,962 | — | 2,040 | 189.9 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,054 | 854 | 1,180 | — | 1,566 | 190.6 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,569 | 1,553 | 1,617 | — | 1,980 | 191.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,796 | 1,619 | 1,875 | — | 2,056 | 190.1 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,148 | 1,000 | 1,217 | — | 1,639 | 190.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,760 | 1,615 | 1,779 | — | 2,149 | 189.9 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,812 | 1,513 | 1,926 | — | 2,031 | 190.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 11.8 | 12.4 |
| console | 7.6 | 9.7 |
| screenshot #card | 146 | 211 |

#### Tasks only one side has a command for

**macos arm64, GitHub-hosted runner**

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
