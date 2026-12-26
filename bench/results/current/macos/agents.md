# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.36; commit: 91f2693; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 12.9 | 9.2 | 13.5 | — | 9.7 | 5.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 10.6 | 9.1 | 12.9 | — | 8.6 | 5.7 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 28.6 | 24.7 | 36.2 | 2.7× | 20.4 | 11.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 41.2 | 33.2 | 62.7 | — | 39.5 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 29.2 | 25.5 | 41.1 | 2.8× | 29.4 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 16.9 | 12.4 | 23.5 | 1.6× | 10.1 | 4.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 6.9 | 6.7 | 7.5 | — | 4.9 | 5.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.0 | 6.7 | 7.2 | — | 5.0 | 5.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 10.9 | 10.2 | 11.1 | — | 8.1 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 11.2 | 10.4 | 11.8 | — | 8.2 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 10.0 | 9.5 | 10.4 | — | 7.3 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 6.2 | 5.9 | 8.0 | — | 4.3 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.5 | 9.9 | 10.7 | — | 8.5 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 10.8 | 9.5 | 16.9 | — | 9.4 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 18.4 | 17.6 | 18.6 | — | 15.9 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 18.6 | 18.0 | 20.3 | 1.0× | 17.0 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 13.8 | 12.9 | 14.2 | 0.8× | 11.6 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 21.3 | 20.8 | 24.8 | 1.2× | 19.4 | 11.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 22.9 | 19.7 | 24.7 | — | 28.9 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 13.9 | 13.5 | 14.1 | 0.6× | 11.8 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 21.2 | 20.3 | 21.6 | 0.9× | 18.3 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.2 | 15.0 | 15.3 | — | 13.1 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 15.5 | 14.7 | 16.2 | 1.0× | 13.3 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.5 | 10.0 | 10.8 | 0.7× | 8.3 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 25.7 | 24.7 | 26.1 | — | 22.7 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 37.9 | 30.5 | 40.6 | — | 28.1 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 35.4 | 31.5 | 43.1 | — | 32.1 | 12.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 35.7 | 32.7 | 44.9 | — | 34.9 | 12.9 |
| rtk summary | 7 | 117 | 124 | — | 57% | 54.7 | 45.5 | 59.4 | — | 49.0 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 24.6 | 21.5 | 26.7 | — | 21.4 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 54.5 | 51.9 | 57.6 | — | 94.9 | 7.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 57.8 | 50.3 | 59.2 | — | 95.6 | 6.6 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 72.7 | 65.7 | 74.6 | — | 119 | 13.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 232 | 224 | 239 | — | 228 | 17.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 197 | 194 | 199 | — | 193 | 13.2 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 55.4 | 50.6 | 62.1 | 1.0× | 101 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 10.1 | 7.8 | 10.5 | — | 7.2 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 8.8 | 8.1 | 10.4 | — | 6.7 | 6.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 13.0 | 10.9 | 13.3 | — | 9.1 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 13.3 | 12.0 | 15.5 | — | 10.0 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 12.4 | 10.9 | 12.8 | — | 8.7 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 7.2 | 5.8 | 10.2 | — | 5.2 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 11.6 | 10.2 | 17.5 | — | 9.6 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 10.9 | 9.9 | 14.4 | — | 8.9 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 24.3 | 22.7 | 24.6 | — | 34.6 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 23.9 | 22.5 | 24.4 | 1.0× | 34.1 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 19.4 | 16.1 | 21.6 | 0.8× | 29.5 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 27.3 | 25.3 | 27.9 | 1.1× | 36.4 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 34.4 | 31.0 | 39.8 | — | 62.3 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 24.1 | 22.8 | 25.6 | 0.7× | 34.1 | 8.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 32.8 | 30.0 | 35.0 | 1.0× | 42.1 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.9 | 15.5 | 16.0 | — | 14.4 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 16.2 | 15.8 | 16.6 | 1.0× | 14.7 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.2 | 11.0 | 11.4 | 0.7× | 9.4 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 27.2 | 25.7 | 27.6 | — | 24.4 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 44.2 | 37.6 | 44.6 | — | 35.1 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 44.5 | 38.8 | 48.0 | — | 39.6 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 49.7 | 44.7 | 62.0 | — | 54.3 | 14.1 |
| rtk summary | 7 | 127 | 134 | — | 57% | 320 | 298 | 329 | — | 313 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 28.8 | 25.7 | 32.9 | — | 25.7 | 12.7 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 146 | 154 | — | 100% | 353 | 328 | 364 | — | 354 | 36.6 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 339 | 328 | 339 | — | 348 | 36.6 |
| raw pytest | 4 | 431 | 435 | — | 100% | 320 | 294 | 332 | — | 324 | 37.0 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 149 | 155 | — | 100% | 73.4 | 70.7 | 75.9 | — | 68.6 | 20.6 |
| rtk cargo test | 4 | 211 | 215 | — | 100% | 65.4 | 62.5 | 76.6 | — | 68.7 | 20.7 |
| raw cargo test | 2 | 3,036 | 3,038 | — | 100% | 56.5 | 48.9 | 58.1 | — | 54.5 | 20.7 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 154 | 119 | 165 | — | 156 | 42.0 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 144 | 126 | 151 | — | 147 | 42.0 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 969 | 854 | 1,048 | — | 1,868 | 249.5 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 948 | 831 | 995 | — | 1,851 | 250.1 |
| raw tsc | 5 | 77 | 82 | — | 100% | 887 | 811 | 930 | — | 1,804 | 254.5 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 239 | 230 | 241 | — | 308 | 79.1 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 228 | 211 | 234 | — | 300 | 78.7 |
| raw eslint | 2 | 196 | 198 | — | 100% | 207 | 201 | 207 | — | 281 | 79.0 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 791 | 798 | — | 100% | 2,223 | 2,198 | 2,302 | — | 4,817 | 104.6 |
| rtk vitest ¹ | 5 | 65 | 70 | — | 0% | 2,191 | 2,125 | 2,203 | — | 4,865 | 102.6 |
| raw vitest | 3 | 1,505 | 1,508 | — | 100% | 2,249 | 2,222 | 2,282 | — | 4,945 | 103.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 185 | 191 | — | 100% | 1,050 | 978 | 1,179 | — | 1,864 | 126.2 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,043 | 974 | 1,119 | — | 1,861 | 126.3 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 1,100 | 959 | 1,106 | — | 1,896 | 126.6 |
| rtk jest | 3 | 1,575 | 1,578 | — | 100% | 834 | 796 | 888 | — | 1,678 | 126.3 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,029 | 917 | 1,054 | — | 1,896 | 126.8 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 154 | 196 | — | 4/4 PNGs | 2,325 | 2,046 | 2,449 | — | 2,391 | 192.4 |
| agent-browser (12 calls) ¹ | 113 | 228 | 341 | — | 4/4 PNGs | 2,755 | 2,522 | 2,860 | — | 2,747 | 189.7 |
| agent-browser batch (1 call) | 119 | 228 | 347 | — | 4/4 PNGs | 2,928 | 2,475 | 2,969 | — | 2,662 | 190.5 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,311 | 1,187 | 1,355 | — | 1,881 | 188.3 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,528 | 1,206 | 1,575 | — | 1,899 | 187.0 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,096 | 1,812 | 2,128 | — | 2,470 | 188.8 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,934 | 1,733 | 2,018 | — | 2,462 | 190.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 222 | 136 | 253 | — | 14.0 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 826 | 785 | 859 | — | 1,250 | 188.4 |
| agent-browser (4 calls) | 32 | 152 | 184 | — | 100% | 1,712 | 1,518 | 1,844 | — | 1,871 | 188.1 |
| agent-browser batch (1 call) | 34 | 154 | 188 | — | 100% | 1,578 | 1,324 | 1,615 | — | 1,746 | 188.1 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,141 | 1,019 | 1,235 | — | 1,559 | 188.3 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,757 | 1,555 | 1,812 | — | 2,206 | 188.6 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,836 | 1,716 | 1,925 | — | 2,179 | 190.0 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,204 | 1,088 | 1,461 | — | 1,698 | 188.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,814 | 1,710 | 1,859 | — | 2,052 | 188.7 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,641 | 1,612 | 1,681 | — | 1,964 | 188.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 13.9 | 13.7 |
| console | 15.5 | 16.5 |
| screenshot #card | 132 | 195 |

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
