# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.34; commit: d45fd4d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 9.7 | 5.9 | 10.3 | — | 10.9 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 9.5 | 7.3 | 10.1 | — | 7.5 | 5.6 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 26.0 | 21.7 | 27.3 | 2.7× | 16.2 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 34.2 | 25.4 | 34.7 | — | 28.2 | 13.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 27.5 | 25.3 | 27.8 | 2.9× | 24.3 | 12.1 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 17.5 | 14.2 | 17.9 | 1.8× | 7.8 | 4.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 7.1 | 5.3 | 8.6 | — | 5.3 | 5.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 6.8 | 4.8 | 7.5 | — | 4.8 | 5.6 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 10.1 | 7.1 | 10.5 | — | 7.2 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.8 | 7.4 | 10.6 | — | 7.1 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 10.2 | 7.0 | 10.8 | — | 6.9 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.0 | 4.5 | 5.7 | — | 3.6 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.7 | 8.6 | 10.2 | — | 7.3 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.5 | 7.8 | 10.1 | — | 6.9 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 19.2 | 13.9 | 20.0 | — | 16.2 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 18.3 | 14.0 | 19.8 | 1.0× | 15.9 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 13.6 | 10.2 | 14.1 | 0.7× | 11.2 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 21.3 | 16.4 | 23.2 | 1.1× | 17.8 | 11.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 16.0 | 14.4 | 20.9 | — | 25.1 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.3 | 11.1 | 13.7 | 0.8× | 11.0 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 18.0 | 16.2 | 20.2 | 1.1× | 16.2 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.1 | 10.8 | 15.4 | — | 12.0 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 16.0 | 11.3 | 16.0 | 1.1× | 12.8 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.6 | 7.2 | 11.1 | 0.7× | 8.0 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 25.4 | 17.3 | 29.6 | — | 21.2 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 34.2 | 22.8 | 40.5 | — | 25.0 | 12.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 33.8 | 23.1 | 39.3 | — | 28.6 | 12.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 33.8 | 23.1 | 35.6 | — | 29.0 | 12.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 48.8 | 35.9 | 49.2 | — | 40.3 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 19.8 | 16.4 | 23.0 | — | 17.9 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 38.7 | 34.5 | 43.3 | — | 70.1 | 7.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 45.9 | 37.3 | 55.3 | — | 78.7 | 6.6 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 65.7 | 55.2 | 72.0 | — | 93.5 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 227 | 208 | 238 | — | 223 | 17.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 204 | 184 | 226 | — | 203 | 13.4 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 53.6 | 37.0 | 63.4 | 1.2× | 87.8 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 11.5 | 7.3 | 16.2 | — | 8.9 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 8.9 | 6.7 | 13.8 | — | 8.3 | 6.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 11.5 | 8.6 | 15.1 | — | 9.6 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 16.3 | 9.5 | 17.0 | — | 11.5 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 13.3 | 8.0 | 14.9 | — | 9.2 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.6 | 4.8 | 5.8 | — | 3.8 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.3 | 8.0 | 10.4 | — | 7.4 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.8 | 7.9 | 10.0 | — | 7.0 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 22.5 | 18.0 | 24.7 | — | 27.5 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 26.2 | 18.0 | 29.3 | 1.2× | 31.1 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 15.6 | 14.2 | 18.6 | 0.7× | 21.5 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 26.1 | 21.9 | 27.8 | 1.2× | 29.0 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 34.4 | 24.3 | 36.6 | — | 56.5 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 23.6 | 17.7 | 30.2 | 0.7× | 32.0 | 8.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 31.8 | 28.5 | 35.5 | 0.9× | 39.2 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.5 | 13.7 | 16.9 | — | 14.0 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 13.7 | 11.5 | 17.5 | 0.9× | 13.5 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.6 | 8.0 | 11.4 | 0.6× | 8.1 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 24.2 | 22.0 | 31.4 | — | 23.3 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 164 | 172 | — | 100% | 38.1 | 26.4 | 42.6 | — | 31.6 | 12.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 36.3 | 28.3 | 38.6 | — | 33.0 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 39.1 | 35.0 | 41.6 | — | 40.9 | 13.9 |
| rtk summary | 7 | 127 | 134 | — | 57% | 288 | 256 | 298 | — | 279 | 13.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 24.2 | 19.1 | 26.5 | — | 20.9 | 12.7 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 145 | 153 | — | 100% | 277 | 271 | 281 | — | 269 | 36.7 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 260 | 249 | 262 | — | 255 | 36.4 |
| raw pytest | 4 | 433 | 437 | — | 100% | 261 | 236 | 267 | — | 253 | 36.4 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 149 | 155 | — | 100% | 66.0 | 50.7 | 69.4 | — | 57.5 | 20.7 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 64.4 | 55.4 | 65.7 | — | 68.5 | 20.7 |
| raw cargo test | 2 | 3,038 | 3,040 | — | 100% | 46.1 | 36.7 | 47.3 | — | 44.5 | 20.7 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 109 | 95.8 | 115 | — | 106 | 42.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 90.1 | 79.1 | 90.9 | — | 97.5 | 42.3 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 577 | 553 | 587 | — | 1,229 | 247.5 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 604 | 584 | 634 | — | 1,282 | 249.1 |
| raw tsc | 5 | 77 | 82 | — | 100% | 602 | 549 | 637 | — | 1,274 | 245.4 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 171 | 163 | 171 | — | 204 | 78.9 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 165 | 157 | 167 | — | 199 | 78.6 |
| raw eslint | 2 | 202 | 204 | — | 100% | 158 | 157 | 158 | — | 197 | 78.9 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 802 | 809 | — | 100% | 1,840 | 1,573 | 1,867 | — | 3,820 | 104.3 |
| rtk vitest ¹ | 5 | 67 | 72 | — | 0% | 1,719 | 1,638 | 1,907 | — | 3,742 | 102.5 |
| raw vitest | 3 | 1,513 | 1,516 | — | 100% | 1,813 | 1,728 | 1,922 | — | 3,881 | 103.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 187 | 193 | — | 100% | 917 | 714 | 989 | — | 1,626 | 126.2 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,173 | 783 | 1,182 | — | 1,819 | 126.3 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 1,049 | 691 | 1,092 | — | 1,683 | 126.1 |
| rtk jest | 3 | 1,578 | 1,581 | — | 100% | 806 | 570 | 971 | — | 1,527 | 126.2 |
| raw npm test | 2 | 752 | 754 | — | 100% | 933 | 706 | 940 | — | 1,584 | 126.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 156 | 198 | — | 4/4 PNGs | 2,254 | 2,193 | 2,282 | — | 2,213 | 192.0 |
| agent-browser (12 calls) ¹ | 113 | 236 | 349 | — | 4/4 PNGs | 2,759 | 2,633 | 2,883 | — | 2,581 | 190.9 |
| agent-browser batch (1 call) | 119 | 236 | 355 | — | 4/4 PNGs | 2,871 | 2,353 | 2,988 | — | 2,651 | 190.2 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,199 | 802 | 1,217 | — | 1,692 | 190.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,504 | 1,152 | 1,535 | — | 1,810 | 187.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,991 | 1,415 | 2,057 | — | 2,230 | 189.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,766 | 1,507 | 1,963 | — | 2,282 | 189.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 236 | 123 | 265 | — | 14.8 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,160 | 1,028 | 1,300 | — | 1,693 | 188.5 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 1,810 | 1,505 | 1,948 | — | 2,163 | 188.2 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 1,659 | 1,498 | 1,926 | — | 2,049 | 187.7 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,100 | 996 | 1,176 | — | 1,623 | 190.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,689 | 1,501 | 2,145 | — | 2,289 | 189.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,680 | 1,634 | 1,861 | — | 2,278 | 188.1 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,365 | 1,154 | 1,387 | — | 1,912 | 189.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,813 | 1,735 | 1,961 | — | 2,169 | 188.0 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,800 | 1,744 | 1,809 | — | 2,122 | 187.9 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 11.8 | 13.6 |
| console | 8.2 | 9.8 |
| screenshot #card | 172 | 209 |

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
