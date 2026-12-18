# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.32; commit: a22a32a; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 8.8 | 8.3 | 14.1 | — | 11.6 | 6.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 11.0 | 8.5 | 14.5 | — | 9.2 | 5.7 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 25.9 | 22.6 | 33.9 | 2.4× | 16.4 | 11.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 32.5 | 29.7 | 36.9 | — | 29.8 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 28.5 | 24.4 | 31.0 | 2.6× | 25.3 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 16.2 | 13.1 | 16.8 | 1.5× | 8.8 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 6.4 | 6.1 | 7.1 | — | 4.7 | 5.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 6.6 | 5.9 | 8.0 | — | 5.2 | 5.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 9.6 | 9.1 | 10.8 | — | 7.8 | 12.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 10.0 | 9.2 | 10.1 | — | 7.5 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 9.6 | 8.6 | 9.8 | — | 7.1 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.0 | 4.9 | 5.2 | — | 3.4 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.0 | 8.5 | 9.4 | — | 6.6 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.3 | 8.6 | 9.9 | — | 6.7 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 16.0 | 15.3 | 17.6 | — | 14.7 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 15.8 | 15.5 | 21.5 | 1.0× | 14.7 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 12.8 | 11.3 | 15.5 | 0.8× | 11.5 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 18.6 | 18.0 | 21.2 | 1.2× | 17.1 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 18.5 | 17.7 | 19.8 | — | 24.8 | 8.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.9 | 12.7 | 13.5 | 0.7× | 11.6 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 20.0 | 18.0 | 20.5 | 1.1× | 17.3 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 13.4 | 11.3 | 14.4 | — | 11.3 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 13.4 | 11.6 | 13.9 | 1.0× | 11.3 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.4 | 7.7 | 9.0 | 0.6× | 7.1 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 21.4 | 19.1 | 23.1 | — | 19.1 | 11.5 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 34.6 | 26.6 | 39.0 | — | 26.4 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 33.5 | 29.6 | 34.4 | — | 28.5 | 12.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 31.2 | 27.8 | 34.6 | — | 29.6 | 12.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 46.9 | 44.3 | 48.3 | — | 43.3 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 21.4 | 20.3 | 21.8 | — | 18.8 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 68.5 | 37.7 | 75.8 | — | 113 | 8.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 67.9 | 46.0 | 69.0 | — | 109 | 6.6 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 90.9 | 73.2 | 97.3 | — | 154 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 339 | 279 | 401 | — | 338 | 17.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 275 | 261 | 315 | — | 287 | 13.4 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 60.5 | 40.0 | 69.8 | 0.9× | 110 | 4.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 10.2 | 8.8 | 13.9 | — | 8.9 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.2 | 8.6 | 14.3 | — | 8.1 | 6.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 12.4 | 10.3 | 15.1 | — | 9.8 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 14.2 | 12.0 | 16.1 | — | 11.0 | 12.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 13.6 | 11.6 | 15.4 | — | 10.3 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.9 | 5.7 | 6.9 | — | 4.3 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.5 | 9.3 | 10.7 | — | 8.4 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 10.6 | 10.1 | 11.4 | — | 8.1 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 27.5 | 21.6 | 29.0 | — | 34.8 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 27.3 | 24.4 | 37.7 | 1.0× | 38.6 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 20.8 | 17.5 | 22.5 | 0.8× | 29.2 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 28.4 | 26.0 | 35.6 | 1.0× | 40.0 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 32.9 | 31.0 | 37.4 | — | 61.4 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 25.1 | 22.7 | 25.4 | 0.8× | 33.1 | 8.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 30.0 | 25.8 | 40.7 | 0.9× | 40.0 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 16.3 | 14.5 | 19.0 | — | 15.7 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 18.0 | 17.1 | 21.0 | 1.1× | 17.2 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.1 | 9.7 | 11.5 | 0.6× | 8.6 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 26.5 | 24.2 | 30.3 | — | 24.7 | 11.5 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 38.2 | 28.3 | 44.3 | — | 28.7 | 12.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 33.9 | 30.2 | 35.0 | — | 31.3 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 39.5 | 34.8 | 47.0 | — | 39.5 | 13.8 |
| rtk summary | 7 | 127 | 134 | — | 57% | 288 | 263 | 321 | — | 283 | 13.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 22.4 | 20.4 | 25.7 | — | 20.2 | 12.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 146 | 154 | — | 100% | 289 | 284 | 306 | — | 297 | 36.6 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 283 | 260 | 297 | — | 281 | 35.9 |
| raw pytest | 4 | 433 | 437 | — | 100% | 276 | 270 | 288 | — | 276 | 36.5 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 149 | 155 | — | 100% | 52.9 | 46.6 | 58.8 | — | 46.5 | 20.6 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 46.7 | 44.8 | 48.8 | — | 51.0 | 20.7 |
| raw cargo test | 2 | 3,038 | 3,040 | — | 100% | 36.1 | 33.9 | 39.6 | — | 37.0 | 20.7 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 704 | 677 | 746 | — | 1,469 | 248.1 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 718 | 608 | 754 | — | 1,462 | 245.3 |
| raw tsc | 5 | 77 | 82 | — | 100% | 732 | 586 | 743 | — | 1,424 | 242.8 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 188 | 180 | 196 | — | 248 | 79.1 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 183 | 167 | 231 | — | 252 | 78.7 |
| raw eslint | 2 | 202 | 204 | — | 100% | 174 | 165 | 257 | — | 255 | 79.1 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 801 | 808 | — | 100% | 1,979 | 1,873 | 2,113 | — | 4,313 | 104.4 |
| rtk vitest ¹ | 5 | 67 | 72 | — | 0% | 1,915 | 1,848 | 1,953 | — | 4,151 | 101.1 |
| raw vitest | 3 | 1,513 | 1,516 | — | 100% | 2,073 | 1,800 | 2,123 | — | 4,344 | 101.8 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 907 | 745 | 925 | — | 1,481 | 126.4 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 876 | 723 | 956 | — | 1,607 | 126.2 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 796 | 732 | 877 | — | 1,497 | 126.3 |
| rtk jest | 3 | 1,580 | 1,583 | — | 100% | 745 | 617 | 827 | — | 1,376 | 126.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 865 | 808 | 955 | — | 1,475 | 125.6 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 156 | 198 | — | 4/4 PNGs | 2,042 | 1,982 | 2,356 | — | 2,146 | 190.6 |
| agent-browser (12 calls) ¹ | 113 | 236 | 349 | — | 4/4 PNGs | 2,519 | 2,323 | 2,707 | — | 2,588 | 190.4 |
| agent-browser batch (1 call) | 119 | 236 | 355 | — | 4/4 PNGs | 2,826 | 2,668 | 2,871 | — | 2,507 | 189.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,478 | 1,212 | 1,520 | — | 2,180 | 188.8 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,816 | 1,506 | 1,877 | — | 2,322 | 187.3 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,549 | 1,987 | 2,648 | — | 2,949 | 189.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 2,587 | 1,931 | 2,600 | — | 3,065 | 189.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 231 | 214 | 237 | — | 18.4 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,187 | 1,013 | 1,236 | — | 1,728 | 190.4 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 1,945 | 1,752 | 2,139 | — | 2,486 | 188.5 |
| agent-browser batch (1 call) | 34 | 154 | 188 | — | 100% | 2,001 | 1,747 | 2,043 | — | 2,437 | 187.8 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,204 | 1,168 | 1,216 | — | 1,787 | 189.1 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,921 | 1,871 | 2,016 | — | 2,282 | 188.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,964 | 1,805 | 2,071 | — | 2,314 | 188.6 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,404 | 1,073 | 1,448 | — | 1,821 | 189.3 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 2,003 | 1,548 | 2,078 | — | 2,171 | 189.4 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,814 | 1,493 | 1,822 | — | 1,952 | 188.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 20.3 | 23.1 |
| console | 10.3 | 14.3 |
| screenshot #card | 187 | 222 |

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
