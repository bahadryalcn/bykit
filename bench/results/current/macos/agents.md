# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.29; commit: 773de2b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 11.0 | 10.0 | 11.9 | — | 12.2 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 12.3 | 9.9 | 17.2 | — | 10.6 | 5.6 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 33.2 | 27.2 | 34.9 | 2.7× | 22.0 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 50.2 | 41.2 | 63.0 | — | 46.3 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 43.9 | 32.4 | 45.6 | 3.6× | 38.2 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 23.3 | 17.5 | 24.7 | 1.9× | 12.1 | 4.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 8.1 | 6.0 | 8.3 | — | 5.7 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 8.1 | 6.0 | 9.1 | — | 5.7 | 5.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 12.5 | 9.2 | 13.5 | — | 9.5 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 13.5 | 9.5 | 14.5 | — | 10.0 | 12.2 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 11.2 | 9.1 | 12.7 | — | 8.6 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 6.8 | 5.3 | 6.9 | — | 4.4 | 3.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 11.9 | 9.8 | 13.2 | — | 9.0 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 11.9 | 9.4 | 13.4 | — | 9.3 | 10.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 23.4 | 18.5 | 28.4 | — | 19.8 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 23.7 | 18.0 | 24.8 | 1.0× | 20.4 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 16.2 | 15.3 | 18.0 | 0.7× | 14.4 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 24.2 | 21.6 | 27.5 | 1.0× | 22.9 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 31.3 | 26.2 | 33.8 | — | 42.4 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 19.5 | 16.6 | 22.1 | 0.6× | 17.3 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 30.8 | 21.8 | 31.5 | 1.0× | 25.5 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 21.9 | 14.8 | 24.5 | — | 18.6 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 24.6 | 15.0 | 25.8 | 1.1× | 19.0 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 13.5 | 11.5 | 14.4 | 0.6× | 11.3 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 36.9 | 28.5 | 38.3 | — | 32.1 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 36.3 | 28.4 | 39.1 | — | 27.6 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 34.3 | 28.3 | 38.1 | — | 30.4 | 12.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 40.8 | 30.2 | 42.5 | — | 34.7 | 12.8 |
| rtk summary | 7 | 117 | 124 | — | 57% | 49.9 | 47.9 | 52.7 | — | 47.4 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 24.6 | 19.2 | 29.1 | — | 20.9 | 12.6 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 61.4 | 44.3 | 76.3 | — | 109 | 8.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 52.3 | 48.0 | 62.7 | — | 97.6 | 6.6 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 85.4 | 77.4 | 90.5 | — | 141 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 280 | 239 | 337 | — | 284 | 17.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 252 | 196 | 269 | — | 242 | 13.4 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 58.0 | 47.2 | 62.3 | 1.1× | 112 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 9.9 | 7.9 | 10.8 | — | 7.7 | 6.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.0 | 7.8 | 12.9 | — | 7.9 | 6.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 10.7 | 10.2 | 15.2 | — | 9.9 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 13.1 | 10.8 | 15.1 | — | 10.4 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 10.4 | 9.8 | 17.5 | — | 9.4 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 6.4 | 5.0 | 7.0 | — | 4.3 | 3.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 11.2 | 8.4 | 12.9 | — | 8.7 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 12.3 | 9.0 | 13.0 | — | 8.9 | 10.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 20.0 | 16.8 | 24.0 | — | 26.5 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 21.4 | 16.4 | 24.9 | 1.1× | 26.3 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 15.2 | 13.6 | 17.7 | 0.8× | 21.4 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 26.6 | 19.2 | 28.8 | 1.3× | 31.6 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 40.1 | 29.8 | 45.2 | — | 65.8 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 26.1 | 20.1 | 26.6 | 0.7× | 31.0 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 36.8 | 25.4 | 39.6 | 0.9× | 41.0 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.1 | 12.9 | 15.1 | — | 13.2 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 14.6 | 13.7 | 15.2 | 1.0× | 13.2 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.9 | 9.0 | 11.5 | 0.7× | 8.6 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 24.8 | 22.6 | 28.6 | — | 23.0 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 40.1 | 32.4 | 58.4 | — | 36.1 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 36.8 | 33.6 | 45.0 | — | 38.0 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 45.6 | 38.3 | 53.4 | — | 50.9 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 338 | 287 | 372 | — | 323 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 30.0 | 23.8 | 33.6 | — | 25.9 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 146 | 154 | — | 100% | 374 | 360 | 383 | — | 365 | 36.3 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 344 | 292 | 385 | — | 356 | 36.6 |
| raw pytest | 4 | 430 | 434 | — | 100% | 318 | 276 | 332 | — | 317 | 36.4 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 148 | 154 | — | 100% | 63.5 | 46.6 | 64.5 | — | 55.2 | 20.6 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 58.3 | 52.4 | 59.4 | — | 61.9 | 20.6 |
| raw cargo test | 2 | 3,035 | 3,037 | — | 100% | 41.3 | 40.2 | 45.5 | — | 42.0 | 20.6 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 772 | 700 | 809 | — | 1,557 | 246.9 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 766 | 697 | 797 | — | 1,540 | 247.9 |
| raw tsc | 5 | 77 | 82 | — | 100% | 811 | 714 | 824 | — | 1,678 | 251.4 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 314 | 225 | 346 | — | 364 | 78.8 |
| rtk lint eslint | 5 | 112 | 117 | — | 100% | 294 | 236 | 367 | — | 382 | 78.4 |
| raw eslint | 2 | 193 | 195 | — | 100% | 319 | 223 | 364 | — | 376 | 78.8 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 789 | 796 | — | 100% | 2,501 | 2,099 | 2,785 | — | 5,053 | 104.1 |
| rtk vitest ¹ | 5 | 64 | 69 | — | 0% | 2,458 | 2,180 | 2,644 | — | 5,100 | 100.6 |
| raw vitest | 3 | 1,501 | 1,504 | — | 100% | 2,262 | 2,158 | 2,511 | — | 5,171 | 103.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 187 | 193 | — | 100% | 959 | 923 | 1,126 | — | 1,770 | 126.2 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,190 | 864 | 1,210 | — | 1,858 | 126.1 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 1,104 | 930 | 1,124 | — | 1,782 | 126.6 |
| rtk jest | 3 | 1,571 | 1,574 | — | 100% | 806 | 728 | 860 | — | 1,560 | 126.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,032 | 953 | 1,162 | — | 1,802 | 123.5 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 153 | 195 | — | 4/4 PNGs | 2,627 | 1,856 | 2,629 | — | 2,243 | 191.9 |
| agent-browser (12 calls) ¹ | 113 | 224 | 337 | — | 4/4 PNGs | 2,775 | 2,524 | 2,835 | — | 2,729 | 191.8 |
| agent-browser batch (1 call) | 119 | 224 | 343 | — | 4/4 PNGs | 2,771 | 2,484 | 2,903 | — | 2,621 | 192.5 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,393 | 1,160 | 1,560 | — | 2,002 | 189.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,575 | 1,462 | 1,665 | — | 1,972 | 188.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,022 | 1,866 | 2,025 | — | 2,658 | 191.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 2,089 | 1,824 | 2,356 | — | 2,502 | 192.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 237 | 158 | 242 | — | 17.2 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,152 | 1,073 | 1,286 | — | 1,843 | 190.0 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 1,854 | 1,655 | 2,198 | — | 2,298 | 189.9 |
| agent-browser batch (1 call) | 34 | 154 | 188 | — | 100% | 1,868 | 1,732 | 1,870 | — | 2,281 | 189.9 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,281 | 1,184 | 1,442 | — | 1,914 | 190.7 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,981 | 1,703 | 2,057 | — | 2,408 | 190.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 2,093 | 1,954 | 2,166 | — | 2,520 | 190.7 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,387 | 1,328 | 1,388 | — | 1,915 | 190.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,923 | 1,882 | 2,131 | — | 2,496 | 190.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,929 | 1,812 | 1,999 | — | 2,297 | 190.9 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 13.3 | 14.4 |
| console | 12.6 | 18.3 |
| screenshot #card | 173 | 202 |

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
