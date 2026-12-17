# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.31; commit: 80923ca; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 7.1 | 6.4 | 7.4 | — | 7.3 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 7.9 | 7.6 | 8.1 | — | 6.5 | 5.6 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 23.5 | 21.8 | 24.7 | 3.0× | 13.5 | 11.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 28.9 | 27.2 | 29.8 | — | 25.9 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 24.1 | 22.4 | 25.9 | 3.1× | 22.0 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 16.1 | 13.6 | 16.2 | 2.0× | 7.1 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 5.2 | 5.1 | 5.4 | — | 3.9 | 5.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 5.0 | 4.7 | 5.1 | — | 3.8 | 5.4 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.7 | 7.4 | 8.8 | — | 6.2 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.7 | 7.5 | 8.5 | — | 6.2 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 7.3 | 7.0 | 8.4 | — | 5.7 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 4.3 | 4.1 | 4.8 | — | 3.1 | 3.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 7.6 | 6.9 | 8.2 | — | 5.9 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 7.3 | 6.8 | 7.5 | — | 5.6 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 11.5 | 11.1 | 12.3 | — | 10.0 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 11.5 | 11.0 | 13.6 | 1.0× | 10.1 | 7.8 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 8.0 | 7.7 | 8.9 | 0.7× | 6.7 | 7.9 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 13.2 | 12.9 | 13.3 | 1.1× | 11.2 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 12.7 | 12.6 | 12.9 | — | 17.8 | 8.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 8.5 | 8.4 | 8.8 | 0.7× | 7.2 | 8.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 14.2 | 13.8 | 14.5 | 1.1× | 12.5 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 11.9 | 11.2 | 12.2 | — | 10.1 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 11.7 | 11.0 | 13.0 | 1.0× | 10.3 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 7.9 | 7.2 | 8.8 | 0.7× | 6.5 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 19.3 | 17.7 | 20.1 | — | 17.3 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 27.3 | 24.6 | 32.3 | — | 21.8 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 27.0 | 25.4 | 28.6 | — | 24.1 | 12.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 26.5 | 25.4 | 28.5 | — | 25.5 | 12.8 |
| rtk summary | 7 | 117 | 124 | — | 57% | 40.4 | 39.5 | 43.0 | — | 38.1 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 18.8 | 18.0 | 20.1 | — | 16.8 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 35.4 | 34.4 | 42.9 | — | 63.2 | 8.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 41.6 | 34.7 | 44.2 | — | 58.0 | 6.6 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 52.9 | 44.2 | 55.4 | — | 76.1 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 216 | 207 | 217 | — | 211 | 17.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 189 | 181 | 191 | — | 185 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 42.1 | 40.6 | 44.3 | 1.0× | 64.0 | 4.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 6.9 | 6.9 | 6.9 | — | 5.4 | 6.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 6.7 | 6.5 | 7.3 | — | 5.4 | 6.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.8 | 8.4 | 9.4 | — | 6.9 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.7 | 9.2 | 9.9 | — | 7.3 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 8.2 | 8.1 | 8.4 | — | 6.2 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 4.7 | 4.6 | 5.1 | — | 3.3 | 3.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 8.1 | 7.9 | 8.8 | — | 6.2 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 8.1 | 7.5 | 8.8 | — | 6.1 | 10.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 16.8 | 16.7 | 18.2 | — | 20.7 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 16.7 | 16.5 | 17.7 | 1.0× | 20.3 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 12.9 | 12.8 | 13.2 | 0.8× | 16.6 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 18.8 | 18.7 | 18.9 | 1.1× | 22.0 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 25.5 | 24.8 | 27.3 | — | 45.9 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 19.1 | 18.7 | 20.4 | 0.7× | 23.2 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 26.2 | 23.8 | 26.7 | 1.0× | 29.8 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.4 | 11.3 | 13.6 | — | 11.5 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 11.5 | 11.2 | 13.8 | 0.9× | 11.4 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.0 | 7.7 | 8.3 | 0.6× | 6.7 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 19.3 | 18.8 | 24.0 | — | 19.1 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 164 | 172 | — | 100% | 39.2 | 31.2 | 40.2 | — | 28.9 | 12.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 33.7 | 31.1 | 39.2 | — | 31.0 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 38.5 | 36.2 | 40.0 | — | 39.1 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 314 | 296 | 325 | — | 290 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 23.2 | 22.0 | 24.0 | — | 20.5 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 146 | 154 | — | 100% | 265 | 255 | 266 | — | 253 | 36.8 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 258 | 240 | 259 | — | 251 | 37.0 |
| raw pytest | 4 | 431 | 435 | — | 100% | 252 | 245 | 262 | — | 250 | 36.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 150 | 156 | — | 100% | 45.3 | 44.1 | 47.4 | — | 40.9 | 20.6 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 42.9 | 42.3 | 45.7 | — | 47.4 | 20.5 |
| raw cargo test | 2 | 3,036 | 3,038 | — | 100% | 36.7 | 34.2 | 39.1 | — | 36.5 | 20.6 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 588 | 547 | 599 | — | 1,169 | 246.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 568 | 541 | 574 | — | 1,144 | 247.3 |
| raw tsc | 5 | 77 | 82 | — | 100% | 553 | 530 | 627 | — | 1,167 | 246.4 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 189 | 162 | 194 | — | 214 | 78.8 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 179 | 158 | 182 | — | 210 | 78.6 |
| raw eslint | 2 | 196 | 198 | — | 100% | 179 | 161 | 180 | — | 211 | 79.0 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 793 | 800 | — | 100% | 1,679 | 1,614 | 1,766 | — | 3,480 | 104.3 |
| rtk vitest ¹ | 5 | 65 | 70 | — | 0% | 1,672 | 1,633 | 1,678 | — | 3,480 | 100.6 |
| raw vitest | 3 | 1,505 | 1,508 | — | 100% | 1,611 | 1,589 | 1,621 | — | 3,383 | 101.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 732 | 710 | 754 | — | 1,287 | 126.2 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 721 | 703 | 763 | — | 1,291 | 125.9 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 708 | 695 | 718 | — | 1,264 | 126.0 |
| rtk jest | 3 | 1,574 | 1,577 | — | 100% | 590 | 565 | 596 | — | 1,165 | 125.9 |
| raw npm test | 2 | 752 | 754 | — | 100% | 697 | 680 | 739 | — | 1,254 | 126.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 154 | 196 | — | 4/4 PNGs | 1,731 | 1,712 | 1,899 | — | 1,572 | 192.7 |
| agent-browser (12 calls) ¹ | 113 | 228 | 341 | — | 4/4 PNGs | 2,419 | 2,153 | 2,436 | — | 1,993 | 192.4 |
| agent-browser batch (1 call) | 119 | 228 | 347 | — | 4/4 PNGs | 2,260 | 2,128 | 2,301 | — | 1,857 | 193.2 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 927 | 861 | 932 | — | 1,271 | 190.3 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,195 | 1,083 | 1,231 | — | 1,463 | 188.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,518 | 1,421 | 1,549 | — | 1,716 | 190.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,445 | 1,421 | 1,480 | — | 1,667 | 193.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 200 | 119 | 242 | — | 10.6 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 831 | 797 | 850 | — | 1,270 | 191.8 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 1,541 | 1,344 | 1,660 | — | 1,691 | 190.4 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 1,545 | 1,487 | 1,551 | — | 1,626 | 189.8 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 828 | 787 | 859 | — | 1,308 | 190.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,482 | 1,315 | 1,534 | — | 1,664 | 190.4 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,459 | 1,364 | 1,492 | — | 1,610 | 190.2 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,073 | 906 | 1,175 | — | 1,338 | 190.7 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,502 | 1,347 | 1,522 | — | 1,604 | 190.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,447 | 1,357 | 1,466 | — | 1,639 | 191.4 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 8.9 | 8.9 |
| console | 7.5 | 9.5 |
| screenshot #card | 169 | 204 |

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
