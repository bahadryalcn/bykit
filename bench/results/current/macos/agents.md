# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.38; commit: 82f0759; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 10.9 | 10.0 | 11.5 | — | 8.6 | 6.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 10.2 | 9.7 | 11.1 | — | 7.9 | 5.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 29.5 | 24.9 | 31.3 | 2.9× | 18.1 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 38.3 | 35.6 | 43.8 | — | 34.2 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 31.9 | 27.8 | 35.1 | 3.1× | 27.5 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 17.7 | 15.1 | 20.4 | 1.7× | 9.3 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 7.4 | 7.2 | 7.6 | — | 5.2 | 5.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.7 | 7.0 | 8.0 | — | 5.4 | 5.6 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 11.2 | 10.3 | 11.7 | — | 8.6 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 11.7 | 10.7 | 11.8 | — | 8.7 | 12.2 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 11.0 | 10.3 | 12.0 | — | 8.2 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 6.2 | 5.8 | 6.7 | — | 4.2 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 11.2 | 10.3 | 12.8 | — | 8.5 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 10.8 | 10.3 | 11.3 | — | 7.9 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 20.4 | 18.7 | 20.7 | — | 16.5 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 20.0 | 18.4 | 20.3 | 1.0× | 16.5 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 14.6 | 13.5 | 15.8 | 0.7× | 12.4 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 23.5 | 21.1 | 27.3 | 1.2× | 20.3 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 27.4 | 21.0 | 41.7 | — | 35.1 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 15.7 | 15.0 | 20.5 | 0.6× | 14.2 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 27.4 | 23.0 | 53.7 | 1.0× | 22.8 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.6 | 12.0 | 12.9 | — | 10.6 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.3 | 11.2 | 13.1 | 1.0× | 10.5 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.3 | 7.8 | 8.3 | 0.7× | 6.5 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 20.9 | 19.8 | 21.4 | — | 18.4 | 11.5 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 32.5 | 26.8 | 39.3 | — | 24.7 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 31.4 | 26.5 | 32.4 | — | 26.0 | 12.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 30.9 | 26.5 | 32.3 | — | 27.8 | 12.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 46.4 | 40.3 | 47.3 | — | 41.6 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 21.4 | 18.5 | 21.5 | — | 17.8 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 41.6 | 37.9 | 45.4 | — | 62.3 | 7.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 45.5 | 41.8 | 45.7 | — | 56.6 | 6.9 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 53.5 | 45.7 | 56.3 | — | 76.1 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 209 | 207 | 210 | — | 207 | 17.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 179 | 178 | 190 | — | 180 | 13.4 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 40.8 | 38.6 | 43.0 | 0.9× | 65.2 | 4.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 7.2 | 7.1 | 7.3 | — | 5.5 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 6.7 | 6.4 | 7.6 | — | 5.3 | 6.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.0 | 8.9 | 10.7 | — | 7.1 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.8 | 9.5 | 10.0 | — | 7.4 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 8.3 | 7.8 | 9.2 | — | 6.2 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.0 | 4.5 | 5.4 | — | 3.4 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 8.2 | 7.9 | 8.7 | — | 6.2 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 8.1 | 7.6 | 8.9 | — | 6.1 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 19.6 | 17.2 | 21.5 | — | 25.2 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 21.7 | 18.7 | 21.8 | 1.1× | 26.1 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 17.3 | 13.1 | 18.2 | 0.9× | 24.1 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 24.0 | 19.2 | 24.9 | 1.2× | 29.3 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 23.6 | 22.9 | 28.9 | — | 45.5 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 17.6 | 16.7 | 22.2 | 0.7× | 23.9 | 8.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 23.9 | 22.3 | 29.1 | 1.0× | 30.3 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.8 | 12.2 | 13.8 | — | 11.8 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.5 | 11.5 | 13.5 | 1.0× | 11.8 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.7 | 8.2 | 10.3 | 0.7× | 7.4 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 21.0 | 20.5 | 22.7 | — | 20.5 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 166 | 174 | — | 100% | 35.4 | 29.1 | 36.8 | — | 27.0 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 31.8 | 30.5 | 35.3 | — | 29.3 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 36.6 | 36.3 | 38.3 | — | 37.9 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 264 | 260 | 264 | — | 259 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 21.2 | 20.6 | 24.1 | — | 19.3 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 145 | 153 | — | 100% | 257 | 245 | 261 | — | 251 | 36.6 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 251 | 248 | 265 | — | 257 | 36.8 |
| raw pytest | 4 | 432 | 436 | — | 100% | 256 | 241 | 258 | — | 254 | 37.3 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 148 | 154 | — | 100% | 61.4 | 41.8 | 67.3 | — | 53.9 | 20.6 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 47.6 | 40.2 | 54.7 | — | 50.0 | 20.6 |
| raw cargo test | 2 | 3,037 | 3,039 | — | 100% | 36.4 | 35.1 | 43.7 | — | 39.2 | 20.6 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 94.3 | 87.8 | 97.5 | — | 95.1 | 42.2 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 83.7 | 80.3 | 83.8 | — | 89.8 | 42.2 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 555 | 539 | 555 | — | 1,158 | 246.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 564 | 525 | 597 | — | 1,167 | 245.0 |
| raw tsc | 5 | 77 | 82 | — | 100% | 533 | 526 | 549 | — | 1,124 | 248.9 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 165 | 157 | 174 | — | 196 | 79.2 |
| rtk lint eslint | 5 | 107 | 112 | — | 100% | 154 | 151 | 162 | — | 189 | 78.6 |
| raw eslint | 2 | 199 | 201 | — | 100% | 147 | 144 | 171 | — | 193 | 79.2 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 799 | 806 | — | 100% | 1,694 | 1,552 | 1,787 | — | 3,501 | 104.2 |
| rtk vitest ¹ | 5 | 66 | 71 | — | 0% | 1,735 | 1,557 | 1,784 | — | 3,534 | 102.5 |
| raw vitest | 3 | 1,509 | 1,512 | — | 100% | 1,666 | 1,601 | 1,835 | — | 3,658 | 103.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 896 | 726 | 911 | — | 1,460 | 126.2 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 725 | 700 | 931 | — | 1,354 | 126.4 |
| rtk test npm test | 5 | 104 | 109 | — | 57% | 892 | 738 | 893 | — | 1,444 | 126.2 |
| rtk jest | 3 | 1,577 | 1,580 | — | 100% | 735 | 582 | 759 | — | 1,247 | 126.1 |
| raw npm test | 2 | 752 | 754 | — | 100% | 751 | 691 | 856 | — | 1,350 | 126.3 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 155 | 197 | — | 4/4 PNGs | 1,852 | 1,600 | 1,890 | — | 1,619 | 192.7 |
| agent-browser (12 calls) ¹ | 113 | 232 | 345 | — | 4/4 PNGs | 2,458 | 2,128 | 2,516 | — | 2,007 | 192.2 |
| agent-browser batch (1 call) | 119 | 232 | 351 | — | 4/4 PNGs | 2,325 | 2,118 | 2,411 | — | 1,790 | 189.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 886 | 832 | 964 | — | 1,314 | 190.1 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,202 | 1,161 | 1,258 | — | 1,414 | 187.3 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,468 | 1,338 | 1,659 | — | 1,719 | 189.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,487 | 1,422 | 1,515 | — | 1,718 | 189.5 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 245 | 192 | 245 | — | 13.3 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 820 | 807 | 902 | — | 1,268 | 188.7 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 1,692 | 1,465 | 1,734 | — | 1,744 | 188.3 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 1,542 | 1,457 | 1,556 | — | 1,650 | 188.7 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 918 | 843 | 920 | — | 1,269 | 188.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,639 | 1,399 | 1,681 | — | 1,788 | 188.6 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,597 | 1,490 | 1,653 | — | 1,738 | 188.4 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,140 | 1,111 | 1,231 | — | 1,500 | 189.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,670 | 1,494 | 1,836 | — | 1,894 | 188.0 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,519 | 1,425 | 1,652 | — | 1,714 | 188.5 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 9.3 | 10.4 |
| console | 8.2 | 10.9 |
| screenshot #card | 124 | 204 |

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
