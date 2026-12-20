# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.33; commit: c1bbbcb; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 15.4 | 10.1 | 17.0 | — | 16.1 | 5.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 15.3 | 10.2 | 16.8 | — | 11.4 | 5.5 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 33.9 | 28.6 | 36.5 | 2.2× | 25.7 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 51.9 | 45.1 | 53.1 | — | 44.7 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 42.6 | 32.7 | 45.2 | 2.8× | 36.7 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 20.7 | 17.8 | 26.9 | 1.3× | 12.3 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 7.6 | 6.7 | 7.7 | — | 5.4 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.6 | 7.1 | 8.0 | — | 5.6 | 5.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 11.6 | 10.2 | 12.3 | — | 8.8 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 11.4 | 10.0 | 12.6 | — | 8.8 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 11.3 | 9.8 | 12.0 | — | 8.2 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.8 | 4.7 | 5.9 | — | 3.9 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.0 | 8.2 | 10.4 | — | 7.3 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.7 | 8.1 | 10.3 | — | 7.0 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 17.4 | 15.1 | 17.7 | — | 14.8 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 17.7 | 15.3 | 19.1 | 1.0× | 15.4 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 13.4 | 10.8 | 14.1 | 0.8× | 11.2 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 19.7 | 17.6 | 21.3 | 1.1× | 17.1 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 22.4 | 18.9 | 23.5 | — | 29.6 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 13.9 | 12.9 | 15.2 | 0.6× | 12.1 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 21.8 | 20.7 | 22.5 | 1.0× | 19.0 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.7 | 10.8 | 14.3 | — | 11.0 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.3 | 11.1 | 15.7 | 1.0× | 11.4 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.0 | 7.7 | 11.2 | 0.8× | 8.3 | 7.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 22.2 | 19.2 | 23.4 | — | 19.7 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 32.8 | 25.3 | 41.6 | — | 29.0 | 13.0 |
| rtk test | 7 | 118 | 125 | — | 14% | 33.5 | 26.5 | 38.1 | — | 29.4 | 12.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 32.5 | 27.9 | 36.1 | — | 31.1 | 12.8 |
| rtk summary | 7 | 117 | 124 | — | 57% | 51.3 | 40.9 | 60.1 | — | 47.5 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 23.0 | 18.4 | 26.7 | — | 21.4 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 36.7 | 34.9 | 55.6 | — | 73.2 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 52.2 | 41.3 | 58.2 | — | 76.2 | 6.5 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 68.8 | 62.7 | 82.3 | — | 104 | 13.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 251 | 218 | 262 | — | 248 | 17.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 222 | 197 | 225 | — | 210 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 53.1 | 46.8 | 56.7 | 1.0× | 88.7 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 7.4 | 7.2 | 8.0 | — | 6.1 | 6.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 7.3 | 7.1 | 9.4 | — | 6.1 | 6.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.1 | 9.0 | 11.3 | — | 7.4 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 11.3 | 9.6 | 13.7 | — | 8.9 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 9.2 | 8.5 | 15.0 | — | 8.0 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 7.4 | 6.4 | 7.6 | — | 5.1 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 12.6 | 11.6 | 15.4 | — | 10.6 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 12.4 | 11.8 | 12.5 | — | 10.0 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 24.4 | 16.9 | 29.1 | — | 31.3 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 22.6 | 17.0 | 27.4 | 0.9× | 32.3 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 19.2 | 15.1 | 23.0 | 0.8× | 29.7 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 25.2 | 19.6 | 34.5 | 1.0× | 35.5 | 11.0 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 34.2 | 29.4 | 36.5 | — | 59.8 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 24.0 | 18.4 | 24.3 | 0.7× | 30.7 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 31.6 | 28.4 | 31.9 | 0.9× | 38.7 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.4 | 12.8 | 15.8 | — | 13.9 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 16.3 | 12.5 | 16.5 | 1.1× | 14.3 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.0 | 8.8 | 11.3 | 0.7× | 8.8 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 27.3 | 21.1 | 28.0 | — | 23.0 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 44.5 | 31.4 | 48.5 | — | 34.1 | 12.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 36.9 | 30.8 | 41.0 | — | 34.1 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 44.7 | 37.6 | 45.3 | — | 45.5 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 278 | 273 | 291 | — | 279 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 23.9 | 21.2 | 35.1 | — | 24.0 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 146 | 154 | — | 100% | 314 | 289 | 320 | — | 304 | 37.6 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 318 | 289 | 319 | — | 307 | 36.8 |
| raw pytest | 4 | 433 | 437 | — | 100% | 300 | 282 | 309 | — | 305 | 36.5 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 148 | 154 | — | 100% | 54.3 | 46.8 | 58.6 | — | 55.2 | 20.7 |
| rtk cargo test | 4 | 211 | 215 | — | 100% | 59.6 | 46.6 | 60.4 | — | 62.8 | 20.6 |
| raw cargo test | 2 | 3,038 | 3,040 | — | 100% | 51.3 | 44.2 | 51.5 | — | 52.0 | 20.6 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 116 | 103 | 141 | — | 127 | 42.2 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 113 | 83.6 | 117 | — | 120 | 42.2 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 701 | 591 | 745 | — | 1,425 | 248.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 727 | 583 | 763 | — | 1,483 | 254.4 |
| raw tsc | 5 | 77 | 82 | — | 100% | 614 | 580 | 644 | — | 1,333 | 247.4 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 216 | 179 | 219 | — | 268 | 79.2 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 212 | 183 | 252 | — | 282 | 78.8 |
| raw eslint | 2 | 202 | 204 | — | 100% | 230 | 182 | 236 | — | 291 | 79.1 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 802 | 809 | — | 100% | 2,185 | 1,868 | 2,188 | — | 4,462 | 104.3 |
| rtk vitest ¹ | 5 | 67 | 72 | — | 0% | 2,004 | 1,819 | 2,311 | — | 4,418 | 102.4 |
| raw vitest | 3 | 1,513 | 1,516 | — | 100% | 2,174 | 1,994 | 2,250 | — | 4,640 | 103.5 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 185 | 191 | — | 100% | 855 | 724 | 945 | — | 1,467 | 125.9 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 949 | 675 | 954 | — | 1,506 | 126.0 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 968 | 690 | 996 | — | 1,600 | 126.6 |
| rtk jest | 3 | 1,578 | 1,581 | — | 100% | 723 | 573 | 771 | — | 1,367 | 126.2 |
| raw npm test | 2 | 752 | 754 | — | 100% | 854 | 658 | 919 | — | 1,525 | 126.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 156 | 198 | — | 4/4 PNGs | 2,294 | 2,050 | 2,678 | — | 2,396 | 190.9 |
| agent-browser (12 calls) ¹ | 113 | 236 | 349 | — | 4/4 PNGs | 2,907 | 2,640 | 2,942 | — | 2,806 | 190.8 |
| agent-browser batch (1 call) | 119 | 236 | 355 | — | 4/4 PNGs | 2,896 | 2,296 | 3,119 | — | 2,545 | 190.5 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 918 | 820 | 982 | — | 1,417 | 188.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,258 | 1,065 | 1,352 | — | 1,546 | 187.2 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,517 | 1,422 | 1,762 | — | 1,810 | 189.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,608 | 1,513 | 1,622 | — | 1,902 | 188.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 221 | 123 | 230 | — | 11.0 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,014 | 942 | 1,186 | — | 1,449 | 188.3 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 1,741 | 1,632 | 1,877 | — | 2,004 | 188.5 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 1,697 | 1,671 | 1,727 | — | 1,894 | 188.3 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,015 | 913 | 1,053 | — | 1,488 | 188.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,635 | 1,488 | 1,703 | — | 1,917 | 188.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,708 | 1,554 | 1,723 | — | 1,951 | 188.7 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,269 | 1,112 | 1,282 | — | 1,664 | 189.2 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,650 | 1,487 | 1,696 | — | 2,017 | 188.1 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,697 | 1,398 | 1,713 | — | 1,864 | 187.5 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 10.2 | 11.3 |
| console | 7.2 | 9.6 |
| screenshot #card | 156 | 208 |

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
