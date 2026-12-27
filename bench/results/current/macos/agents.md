# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.37; commit: 6d697ff; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 9.9 | 9.0 | 13.5 | — | 9.1 | 5.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 9.8 | 9.0 | 11.4 | — | 8.3 | 5.7 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 28.1 | 24.8 | 30.8 | 2.9× | 18.6 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 40.0 | 34.3 | 45.7 | — | 36.2 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 27.6 | 26.6 | 32.2 | 2.8× | 26.2 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 20.0 | 15.2 | 29.6 | 2.0× | 9.9 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 7.0 | 6.2 | 8.1 | — | 5.2 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 6.7 | 6.1 | 7.5 | — | 5.1 | 5.4 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 11.0 | 9.9 | 12.8 | — | 8.8 | 12.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 11.0 | 9.9 | 11.5 | — | 8.3 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 10.6 | 9.0 | 10.8 | — | 7.6 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.4 | 4.8 | 6.9 | — | 4.0 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.4 | 8.7 | 9.4 | — | 6.9 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.5 | 9.2 | 10.3 | — | 7.2 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 18.6 | 14.0 | 20.1 | — | 15.7 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 17.8 | 15.4 | 19.0 | 1.0× | 15.5 | 7.9 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 12.3 | 9.0 | 13.1 | 0.7× | 9.7 | 7.9 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 21.8 | 16.8 | 23.5 | 1.2× | 18.9 | 11.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 19.6 | 18.0 | 20.5 | — | 28.5 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.5 | 11.7 | 13.0 | 0.6× | 10.9 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 20.4 | 18.3 | 20.9 | 1.0× | 17.2 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.4 | 13.8 | 15.8 | — | 13.1 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 17.5 | 15.4 | 18.8 | 1.1× | 15.0 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.0 | 9.3 | 11.3 | 0.7× | 8.7 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 24.9 | 23.4 | 27.1 | — | 22.3 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 30.6 | 26.7 | 35.3 | — | 24.5 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 31.3 | 22.9 | 36.8 | — | 26.6 | 12.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 35.1 | 22.6 | 36.3 | — | 29.3 | 12.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 46.5 | 36.7 | 49.8 | — | 42.3 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 19.1 | 16.7 | 22.5 | — | 17.7 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 59.8 | 43.1 | 61.7 | — | 95.2 | 7.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 55.4 | 46.3 | 60.9 | — | 79.0 | 6.6 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 78.1 | 57.7 | 86.2 | — | 117 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 268 | 243 | 345 | — | 285 | 17.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 238 | 211 | 277 | — | 241 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 64.5 | 41.7 | 69.6 | 1.2× | 106 | 4.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 7.4 | 6.8 | 7.8 | — | 5.7 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 7.4 | 7.0 | 7.7 | — | 5.7 | 6.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.7 | 8.9 | 12.3 | — | 7.8 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 11.4 | 9.6 | 12.3 | — | 8.5 | 12.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 10.6 | 8.8 | 11.0 | — | 7.7 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.3 | 5.1 | 6.0 | — | 3.8 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.6 | 8.3 | 11.4 | — | 7.9 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.2 | 8.2 | 11.0 | — | 7.3 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 24.1 | 20.3 | 25.2 | — | 32.3 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 23.4 | 18.5 | 23.9 | 1.0× | 30.4 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 20.0 | 17.3 | 20.7 | 0.8× | 29.2 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 27.5 | 25.3 | 27.8 | 1.1× | 37.0 | 11.0 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 37.0 | 32.0 | 38.8 | — | 62.2 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 23.9 | 22.4 | 29.1 | 0.6× | 33.3 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 33.2 | 29.9 | 34.7 | 0.9× | 41.6 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 17.9 | 15.3 | 20.6 | — | 16.1 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 18.9 | 16.4 | 20.2 | 1.1× | 16.8 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.2 | 10.0 | 13.9 | 0.6× | 10.4 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 29.9 | 26.1 | 35.0 | — | 27.4 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 164 | 172 | — | 100% | 48.2 | 32.5 | 50.6 | — | 32.4 | 12.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 40.6 | 27.1 | 45.1 | — | 36.6 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 48.0 | 35.2 | 51.6 | — | 46.8 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 293 | 248 | 308 | — | 291 | 13.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 22.4 | 18.5 | 26.1 | — | 20.4 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 145 | 153 | — | 100% | 307 | 296 | 381 | — | 324 | 37.0 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 336 | 263 | 347 | — | 320 | 36.5 |
| raw pytest | 4 | 433 | 437 | — | 100% | 317 | 250 | 327 | — | 313 | 36.5 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 147 | 153 | — | 100% | 67.1 | 49.0 | 78.0 | — | 59.4 | 20.7 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 79.4 | 49.8 | 82.9 | — | 72.8 | 20.6 |
| raw cargo test | 2 | 3,038 | 3,040 | — | 100% | 50.8 | 48.5 | 55.6 | — | 54.0 | 20.6 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 106 | 93.9 | 130 | — | 117 | 42.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 114 | 93.5 | 118 | — | 115 | 42.1 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 791 | 654 | 810 | — | 1,457 | 246.2 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 807 | 665 | 909 | — | 1,583 | 246.7 |
| raw tsc | 5 | 77 | 82 | — | 100% | 734 | 685 | 737 | — | 1,390 | 250.6 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 254 | 225 | 257 | — | 307 | 79.0 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 247 | 207 | 258 | — | 297 | 78.7 |
| raw eslint | 2 | 202 | 204 | — | 100% | 229 | 208 | 232 | — | 288 | 79.0 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 801 | 808 | — | 100% | 2,106 | 2,041 | 2,134 | — | 4,369 | 104.6 |
| rtk vitest ¹ | 5 | 67 | 72 | — | 0% | 2,337 | 1,756 | 2,382 | — | 4,524 | 102.8 |
| raw vitest | 3 | 1,513 | 1,516 | — | 100% | 2,156 | 1,767 | 2,274 | — | 4,454 | 103.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 856 | 701 | 955 | — | 1,559 | 126.6 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 802 | 682 | 886 | — | 1,387 | 126.2 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 927 | 742 | 940 | — | 1,522 | 126.3 |
| rtk jest | 3 | 1,581 | 1,584 | — | 100% | 760 | 694 | 796 | — | 1,403 | 126.2 |
| raw npm test | 2 | 752 | 754 | — | 100% | 866 | 672 | 923 | — | 1,499 | 126.1 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 156 | 198 | — | 4/4 PNGs | 1,917 | 1,657 | 1,963 | — | 1,725 | 190.8 |
| agent-browser (12 calls) ¹ | 113 | 236 | 349 | — | 4/4 PNGs | 2,301 | 2,264 | 2,336 | — | 2,181 | 189.4 |
| agent-browser batch (1 call) | 119 | 236 | 355 | — | 4/4 PNGs | 2,596 | 2,514 | 2,602 | — | 2,191 | 189.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,045 | 995 | 1,139 | — | 1,632 | 188.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,393 | 1,320 | 1,630 | — | 1,788 | 187.7 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,748 | 1,684 | 1,749 | — | 2,149 | 189.8 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,749 | 1,657 | 1,903 | — | 2,107 | 188.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 218 | 147 | 220 | — | 15.4 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,095 | 1,004 | 1,110 | — | 1,484 | 188.5 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 1,720 | 1,413 | 1,838 | — | 2,045 | 187.7 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 1,652 | 1,494 | 1,817 | — | 1,951 | 188.2 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,105 | 810 | 1,128 | — | 1,557 | 188.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,813 | 1,542 | 1,822 | — | 2,079 | 188.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,948 | 1,405 | 2,010 | — | 1,971 | 188.3 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,301 | 1,098 | 1,387 | — | 1,726 | 189.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,883 | 1,626 | 1,933 | — | 2,612 | 189.4 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,713 | 1,619 | 2,103 | — | 2,393 | 188.5 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 17.3 | 14.7 |
| console | 15.7 | 15.6 |
| screenshot #card | 114 | 186 |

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
