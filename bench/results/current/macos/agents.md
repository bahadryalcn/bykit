# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.33; commit: e0a11dc; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 8.8 | 7.0 | 9.8 | — | 9.4 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 8.7 | 7.7 | 9.8 | — | 7.0 | 5.6 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 24.5 | 22.9 | 29.5 | 2.8× | 14.7 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 31.8 | 26.9 | 32.8 | — | 27.2 | 13.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 25.0 | 22.0 | 26.6 | 2.9× | 22.5 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 16.8 | 15.2 | 17.6 | 1.9× | 7.4 | 4.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 7.0 | 6.8 | 7.4 | — | 5.0 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.1 | 6.7 | 7.4 | — | 5.1 | 5.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 10.9 | 10.2 | 11.1 | — | 8.3 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 10.2 | 10.0 | 11.6 | — | 8.0 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 9.6 | 8.8 | 10.2 | — | 7.2 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.5 | 5.2 | 5.5 | — | 3.6 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.3 | 8.9 | 9.5 | — | 6.9 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.4 | 8.8 | 9.6 | — | 7.0 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 17.7 | 14.5 | 20.8 | — | 14.8 | 7.8 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 18.1 | 15.6 | 26.9 | 1.0× | 17.4 | 7.8 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 12.2 | 9.8 | 14.2 | 0.7× | 10.1 | 7.8 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 21.5 | 17.8 | 22.0 | 1.2× | 17.8 | 11.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 18.2 | 16.5 | 26.2 | — | 27.2 | 8.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 11.8 | 9.6 | 13.2 | 0.7× | 9.9 | 8.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 17.8 | 15.8 | 21.2 | 1.0× | 15.9 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 14.5 | 13.4 | 15.7 | — | 12.6 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 14.0 | 13.3 | 15.3 | 1.0× | 12.2 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.3 | 8.3 | 10.7 | 0.7× | 7.9 | 7.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 23.0 | 21.5 | 26.2 | — | 21.2 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 37.5 | 28.0 | 39.1 | — | 27.5 | 12.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 33.5 | 30.0 | 37.1 | — | 29.0 | 12.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 32.6 | 29.8 | 33.7 | — | 30.7 | 12.8 |
| rtk summary | 7 | 117 | 124 | — | 57% | 48.8 | 42.6 | 55.8 | — | 47.1 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 22.6 | 20.1 | 23.8 | — | 20.2 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 44.9 | 34.4 | 45.6 | — | 73.3 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 43.1 | 39.2 | 50.5 | — | 62.5 | 6.6 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 56.4 | 54.8 | 60.1 | — | 88.3 | 13.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 225 | 220 | 242 | — | 228 | 17.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 191 | 181 | 208 | — | 192 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 48.7 | 38.4 | 53.4 | 1.1× | 74.0 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 7.3 | 6.7 | 7.8 | — | 5.6 | 6.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 7.1 | 6.6 | 8.6 | — | 5.6 | 6.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.1 | 8.5 | 9.4 | — | 7.1 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.7 | 9.0 | 11.9 | — | 7.6 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 8.3 | 8.2 | 10.6 | — | 6.6 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.2 | 4.5 | 6.0 | — | 3.6 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.2 | 8.1 | 11.4 | — | 7.3 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 8.9 | 8.2 | 10.7 | — | 7.3 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 19.8 | 17.3 | 24.6 | — | 25.9 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 18.9 | 16.8 | 24.6 | 1.0× | 26.4 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 13.5 | 12.7 | 20.0 | 0.7× | 20.5 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 20.2 | 19.3 | 24.8 | 1.0× | 26.8 | 11.0 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 24.8 | 23.0 | 31.5 | — | 47.3 | 8.8 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 22.7 | 17.6 | 23.5 | 0.9× | 28.3 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 25.9 | 22.8 | 30.5 | 1.0× | 31.2 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 13.0 | 11.9 | 14.2 | — | 12.2 | 8.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.4 | 12.2 | 13.0 | 1.0× | 11.7 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.8 | 8.5 | 10.3 | 0.7× | 8.1 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 23.2 | 20.3 | 24.4 | — | 20.6 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 167 | 175 | — | 100% | 41.6 | 34.5 | 46.6 | — | 32.6 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 37.7 | 30.1 | 39.9 | — | 34.1 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 45.3 | 34.2 | 50.0 | — | 43.5 | 13.9 |
| rtk summary | 7 | 127 | 134 | — | 57% | 302 | 270 | 327 | — | 294 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 26.7 | 20.6 | 32.2 | — | 24.1 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 145 | 153 | — | 100% | 272 | 264 | 286 | — | 269 | 36.9 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 270 | 266 | 282 | — | 273 | 36.3 |
| raw pytest | 4 | 432 | 436 | — | 100% | 281 | 260 | 286 | — | 278 | 36.4 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 148 | 154 | — | 100% | 48.2 | 43.6 | 59.9 | — | 50.5 | 20.7 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 54.8 | 43.3 | 58.4 | — | 56.0 | 20.6 |
| raw cargo test | 2 | 3,037 | 3,039 | — | 100% | 42.6 | 32.5 | 48.5 | — | 42.4 | 20.6 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 105 | 92.4 | 111 | — | 111 | 42.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 93.2 | 84.8 | 96.1 | — | 99.6 | 42.2 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 697 | 635 | 783 | — | 1,436 | 248.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 630 | 580 | 800 | — | 1,439 | 251.3 |
| raw tsc | 5 | 77 | 82 | — | 100% | 643 | 610 | 670 | — | 1,423 | 247.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 173 | 170 | 174 | — | 207 | 79.0 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 165 | 162 | 166 | — | 207 | 78.7 |
| raw eslint | 2 | 199 | 201 | — | 100% | 158 | 155 | 171 | — | 215 | 79.2 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 798 | 805 | — | 100% | 2,181 | 1,941 | 2,295 | — | 4,631 | 104.1 |
| rtk vitest ¹ | 5 | 66 | 71 | — | 0% | 2,102 | 2,055 | 2,292 | — | 4,647 | 100.9 |
| raw vitest | 3 | 1,509 | 1,512 | — | 100% | 2,170 | 1,878 | 2,331 | — | 4,564 | 101.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 1,045 | 916 | 1,051 | — | 1,756 | 126.1 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 928 | 877 | 939 | — | 1,600 | 126.3 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 931 | 797 | 935 | — | 1,564 | 126.5 |
| rtk jest | 3 | 1,579 | 1,582 | — | 100% | 778 | 742 | 794 | — | 1,450 | 126.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 909 | 873 | 946 | — | 1,592 | 126.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 155 | 197 | — | 4/4 PNGs | 2,394 | 2,227 | 2,443 | — | 2,590 | 192.1 |
| agent-browser (12 calls) ¹ | 113 | 232 | 345 | — | 4/4 PNGs | 2,749 | 2,509 | 2,881 | — | 2,795 | 189.4 |
| agent-browser batch (1 call) | 119 | 232 | 351 | — | 4/4 PNGs | 3,284 | 2,765 | 3,357 | — | 3,250 | 190.1 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,567 | 1,179 | 1,847 | — | 2,053 | 188.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,547 | 1,520 | 1,548 | — | 1,957 | 188.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,990 | 1,637 | 2,196 | — | 2,569 | 190.8 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 2,255 | 1,619 | 2,259 | — | 2,657 | 189.7 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 244 | 207 | 258 | — | 18.2 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,236 | 1,180 | 1,325 | — | 1,828 | 189.0 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 1,878 | 1,822 | 2,124 | — | 2,434 | 188.2 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 2,119 | 1,849 | 2,194 | — | 2,344 | 189.4 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,260 | 1,143 | 1,304 | — | 1,784 | 188.6 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 2,068 | 2,043 | 2,240 | — | 2,726 | 189.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 2,221 | 1,814 | 2,392 | — | 2,622 | 188.5 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,604 | 1,339 | 1,716 | — | 2,090 | 189.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 2,140 | 2,001 | 2,165 | — | 2,612 | 190.9 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,995 | 1,923 | 2,076 | — | 2,320 | 188.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 11.7 | 12.7 |
| console | 7.4 | 9.6 |
| screenshot #card | 154 | 174 |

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
