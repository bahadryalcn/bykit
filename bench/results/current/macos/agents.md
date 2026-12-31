# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.39; commit: 8fd6cee; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 11.1 | 10.6 | 13.5 | — | 9.2 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 12.5 | 11.1 | 13.0 | — | 9.9 | 5.8 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 30.8 | 30.0 | 33.7 | 2.5× | 20.8 | 11.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 46.4 | 39.0 | 48.1 | — | 39.8 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 33.5 | 30.1 | 36.9 | 2.7× | 31.9 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 19.2 | 15.4 | 25.2 | 1.5× | 11.1 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 8.5 | 6.9 | 9.4 | — | 6.1 | 5.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.8 | 7.3 | 8.4 | — | 5.8 | 5.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 12.1 | 10.8 | 13.3 | — | 9.1 | 12.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 12.5 | 11.6 | 14.2 | — | 10.0 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 11.5 | 10.4 | 13.2 | — | 8.6 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 6.9 | 6.7 | 7.8 | — | 4.8 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 12.2 | 11.8 | 12.4 | — | 9.3 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 12.2 | 10.9 | 12.8 | — | 8.7 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 18.6 | 17.0 | 19.9 | — | 16.2 | 7.8 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 18.7 | 17.1 | 21.0 | 1.0× | 17.2 | 7.8 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 13.1 | 11.4 | 14.0 | 0.7× | 11.3 | 7.8 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 22.3 | 20.3 | 23.3 | 1.2× | 19.9 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 21.2 | 19.7 | 21.8 | — | 29.2 | 8.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.4 | 11.3 | 12.7 | 0.6× | 10.3 | 8.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 23.1 | 21.0 | 23.7 | 1.1× | 18.9 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 18.0 | 17.1 | 18.6 | — | 15.1 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 16.9 | 16.0 | 18.0 | 0.9× | 14.7 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 12.5 | 10.6 | 17.4 | 0.7× | 10.9 | 7.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 30.0 | 28.1 | 30.1 | — | 26.3 | 11.5 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 46.5 | 40.0 | 48.9 | — | 34.6 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 48.7 | 33.4 | 53.1 | — | 37.5 | 12.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 41.7 | 32.7 | 48.9 | — | 37.1 | 12.8 |
| rtk summary | 7 | 117 | 124 | — | 57% | 63.6 | 52.2 | 70.8 | — | 57.6 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 26.3 | 24.3 | 29.5 | — | 23.9 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 66.4 | 59.1 | 74.9 | — | 114 | 7.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 64.5 | 43.3 | 69.6 | — | 118 | 6.8 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 91.5 | 73.2 | 97.7 | — | 141 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 397 | 325 | 403 | — | 368 | 17.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 321 | 261 | 361 | — | 311 | 13.4 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 61.6 | 49.2 | 65.3 | 1.0× | 113 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 9.0 | 8.4 | 9.4 | — | 6.8 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 9.6 | 8.5 | 9.9 | — | 7.3 | 6.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 14.1 | 11.3 | 14.6 | — | 10.0 | 12.5 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 13.5 | 12.7 | 19.8 | — | 10.5 | 12.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 12.1 | 11.0 | 17.0 | — | 9.5 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 6.3 | 5.9 | 6.7 | — | 4.4 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.9 | 10.3 | 11.9 | — | 8.6 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 10.9 | 10.6 | 14.1 | — | 8.8 | 10.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 24.7 | 22.6 | 25.1 | — | 34.2 | 8.4 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 25.0 | 21.2 | 25.8 | 1.0× | 32.1 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 19.6 | 18.2 | 21.2 | 0.8× | 28.8 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 27.8 | 25.7 | 28.6 | 1.1× | 36.4 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 37.0 | 33.7 | 40.2 | — | 67.5 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 24.3 | 21.2 | 24.6 | 0.7× | 32.7 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 32.8 | 31.1 | 39.3 | 0.9× | 41.7 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 16.7 | 14.6 | 18.2 | — | 15.5 | 8.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 16.1 | 14.0 | 18.4 | 1.0× | 14.9 | 8.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.4 | 10.7 | 12.6 | 0.7× | 9.7 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 27.5 | 26.4 | 29.2 | — | 25.4 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 47.2 | 38.8 | 52.2 | — | 40.4 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 44.6 | 42.9 | 52.4 | — | 42.7 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 58.3 | 46.0 | 60.6 | — | 55.6 | 13.9 |
| rtk summary | 7 | 127 | 134 | — | 57% | 361 | 330 | 424 | — | 369 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 31.7 | 29.1 | 33.9 | — | 27.7 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 145 | 153 | — | 100% | 406 | 389 | 438 | — | 409 | 36.8 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 376 | 375 | 392 | — | 380 | 36.8 |
| raw pytest | 4 | 432 | 436 | — | 100% | 392 | 366 | 416 | — | 386 | 36.9 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 147 | 153 | — | 100% | 68.3 | 54.2 | 68.8 | — | 66.4 | 20.6 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 68.4 | 63.2 | 70.3 | — | 79.0 | 20.6 |
| raw cargo test | 2 | 3,037 | 3,039 | — | 100% | 49.4 | 49.0 | 53.5 | — | 56.2 | 20.6 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 159 | 133 | 173 | — | 167 | 42.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 128 | 108 | 159 | — | 150 | 42.0 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,067 | 930 | 1,069 | — | 1,982 | 246.7 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,095 | 919 | 1,231 | — | 2,046 | 248.4 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,010 | 972 | 1,093 | — | 2,001 | 252.0 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 271 | 252 | 277 | — | 351 | 79.0 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 298 | 237 | 312 | — | 359 | 78.5 |
| raw eslint | 2 | 199 | 201 | — | 100% | 249 | 222 | 258 | — | 320 | 79.0 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 797 | 804 | — | 100% | 2,439 | 2,336 | 2,470 | — | 5,243 | 104.5 |
| rtk vitest ¹ | 5 | 66 | 71 | — | 0% | 2,484 | 2,242 | 2,516 | — | 5,307 | 102.6 |
| raw vitest | 3 | 1,509 | 1,512 | — | 100% | 2,658 | 2,428 | 2,755 | — | 5,553 | 103.5 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 185 | 191 | — | 100% | 1,231 | 1,184 | 1,233 | — | 2,128 | 126.9 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,225 | 1,128 | 1,249 | — | 2,098 | 126.3 |
| rtk test npm test | 5 | 104 | 109 | — | 57% | 1,194 | 1,069 | 1,247 | — | 2,054 | 126.1 |
| rtk jest | 3 | 1,578 | 1,581 | — | 100% | 994 | 969 | 1,023 | — | 1,882 | 126.3 |
| raw npm test | 2 | 747 | 749 | — | 100% | 1,316 | 1,090 | 1,408 | — | 2,216 | 125.6 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 155 | 197 | — | 4/4 PNGs | 2,592 | 2,203 | 2,704 | — | 2,561 | 190.6 |
| agent-browser (12 calls) ¹ | 113 | 232 | 345 | — | 4/4 PNGs | 3,260 | 2,937 | 3,370 | — | 3,150 | 190.3 |
| agent-browser batch (1 call) | 119 | 232 | 351 | — | 4/4 PNGs | 3,010 | 2,821 | 3,138 | — | 3,011 | 190.3 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,316 | 1,295 | 1,333 | — | 1,991 | 188.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,663 | 1,563 | 1,664 | — | 2,183 | 187.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,413 | 2,121 | 2,448 | — | 2,823 | 189.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 2,084 | 1,824 | 2,202 | — | 2,642 | 189.7 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 130 | 123 | 196 | — | 16.0 | 7.7 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,223 | 1,176 | 1,363 | — | 1,875 | 189.2 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 2,386 | 2,005 | 2,537 | — | 2,744 | 188.8 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 2,132 | 1,882 | 2,442 | — | 2,499 | 188.0 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,302 | 1,193 | 1,447 | — | 1,988 | 188.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 2,160 | 1,812 | 2,268 | — | 2,489 | 190.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 2,195 | 1,949 | 2,197 | — | 2,521 | 188.5 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,456 | 1,123 | 1,605 | — | 1,955 | 189.3 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 2,028 | 1,782 | 2,185 | — | 2,425 | 188.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,941 | 1,918 | 1,983 | — | 2,382 | 188.6 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 15.0 | 15.8 |
| console | 15.6 | 20.5 |
| screenshot #card | 137 | 186 |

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
