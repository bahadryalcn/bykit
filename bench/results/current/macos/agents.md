# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.36; commit: 869656d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 8.4 | 7.2 | 8.8 | — | 6.7 | 5.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 8.9 | 7.0 | 10.3 | — | 6.5 | 5.7 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 23.3 | 20.3 | 25.8 | 2.6× | 16.0 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 33.7 | 29.4 | 40.8 | — | 28.2 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 24.0 | 20.7 | 28.2 | 2.7× | 22.7 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 14.7 | 12.2 | 15.3 | 1.7× | 6.6 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 6.9 | 6.3 | 7.9 | — | 5.2 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 6.9 | 5.7 | 7.3 | — | 4.9 | 5.4 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 10.9 | 9.2 | 11.1 | — | 8.2 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 11.3 | 9.9 | 11.8 | — | 8.4 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 10.0 | 8.5 | 11.0 | — | 7.6 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.8 | 4.5 | 6.1 | — | 4.3 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.9 | 8.7 | 11.5 | — | 7.4 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 10.1 | 8.2 | 11.1 | — | 7.3 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 16.1 | 13.5 | 17.4 | — | 13.9 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 15.2 | 13.4 | 16.6 | 0.9× | 13.3 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 10.5 | 10.1 | 12.4 | 0.7× | 10.0 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 18.3 | 15.8 | 19.4 | 1.1× | 16.7 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 21.2 | 18.0 | 24.4 | — | 28.6 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 14.1 | 13.6 | 15.3 | 0.7× | 12.4 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 21.4 | 18.7 | 21.9 | 1.0× | 18.4 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.0 | 14.8 | 16.0 | — | 13.1 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 15.8 | 12.6 | 16.4 | 1.1× | 13.8 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.2 | 7.8 | 11.9 | 0.7× | 8.4 | 7.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 28.0 | 25.2 | 30.6 | — | 24.7 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 38.6 | 30.0 | 40.1 | — | 29.7 | 12.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 34.5 | 32.2 | 36.2 | — | 29.6 | 12.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 32.7 | 29.0 | 35.5 | — | 30.6 | 12.9 |
| rtk summary | 7 | 117 | 124 | — | 57% | 51.0 | 46.7 | 53.9 | — | 47.2 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 23.6 | 21.4 | 25.9 | — | 20.9 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 60.7 | 55.4 | 66.9 | — | 96.6 | 7.5 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 52.5 | 42.0 | 64.5 | — | 88.8 | 6.5 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 76.8 | 57.8 | 78.6 | — | 114 | 13.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 251 | 229 | 265 | — | 247 | 17.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 212 | 200 | 219 | — | 207 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 56.2 | 47.3 | 63.2 | 1.1× | 93.1 | 4.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 6.9 | 6.3 | 7.6 | — | 5.4 | 6.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 7.2 | 5.9 | 7.9 | — | 5.5 | 6.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.8 | 8.0 | 9.5 | — | 7.3 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.4 | 8.1 | 10.5 | — | 7.1 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 9.2 | 7.8 | 10.0 | — | 6.6 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 8.0 | 6.4 | 11.4 | — | 5.9 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 13.2 | 11.0 | 15.2 | — | 9.7 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 14.7 | 10.1 | 17.1 | — | 10.8 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 24.7 | 16.9 | 25.8 | — | 30.0 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 20.9 | 17.0 | 25.2 | 0.8× | 26.7 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 17.3 | 13.0 | 19.1 | 0.7× | 23.5 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 26.2 | 19.1 | 28.9 | 1.1× | 30.6 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 24.7 | 21.7 | 28.3 | — | 45.4 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 17.4 | 16.1 | 19.4 | 0.7× | 23.1 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 24.3 | 21.4 | 28.5 | 1.0× | 28.9 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.7 | 12.0 | 12.8 | — | 11.6 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.5 | 11.5 | 12.5 | 1.0× | 11.3 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.4 | 8.3 | 9.3 | 0.7× | 7.2 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 21.3 | 18.6 | 21.6 | — | 18.6 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 163 | 171 | — | 100% | 38.7 | 33.2 | 40.0 | — | 30.0 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 34.1 | 31.2 | 35.8 | — | 31.2 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 40.2 | 34.6 | 41.3 | — | 40.8 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 293 | 276 | 303 | — | 284 | 13.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 24.7 | 20.3 | 26.2 | — | 21.2 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 144 | 152 | — | 100% | 252 | 226 | 253 | — | 253 | 36.2 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 226 | 224 | 249 | — | 242 | 36.4 |
| raw pytest | 4 | 431 | 435 | — | 100% | 231 | 217 | 247 | — | 242 | 36.3 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 145 | 151 | — | 100% | 54.8 | 50.4 | 63.6 | — | 52.3 | 20.6 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 59.9 | 42.5 | 61.8 | — | 58.7 | 20.6 |
| raw cargo test | 2 | 3,036 | 3,038 | — | 100% | 46.4 | 34.3 | 52.8 | — | 47.1 | 20.6 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 128 | 113 | 132 | — | 127 | 42.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 114 | 104 | 115 | — | 124 | 42.1 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 878 | 682 | 978 | — | 1,681 | 252.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 848 | 680 | 871 | — | 1,547 | 255.5 |
| raw tsc | 5 | 77 | 82 | — | 100% | 902 | 769 | 919 | — | 1,814 | 256.1 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 194 | 188 | 203 | — | 246 | 79.0 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 200 | 190 | 212 | — | 265 | 78.6 |
| raw eslint | 2 | 196 | 198 | — | 100% | 228 | 171 | 244 | — | 267 | 78.9 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 793 | 800 | — | 100% | 1,951 | 1,836 | 2,064 | — | 4,196 | 104.6 |
| rtk vitest ¹ | 5 | 65 | 70 | — | 0% | 2,105 | 1,916 | 2,123 | — | 4,607 | 102.7 |
| raw vitest | 3 | 1,505 | 1,508 | — | 100% | 2,047 | 1,906 | 2,185 | — | 4,493 | 102.0 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 184 | 190 | — | 100% | 949 | 879 | 998 | — | 1,651 | 126.4 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 963 | 925 | 965 | — | 1,728 | 125.9 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 910 | 902 | 979 | — | 1,653 | 126.5 |
| rtk jest | 3 | 1,575 | 1,578 | — | 100% | 781 | 744 | 806 | — | 1,497 | 126.1 |
| raw npm test | 2 | 752 | 754 | — | 100% | 934 | 851 | 1,005 | — | 1,663 | 126.1 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 154 | 196 | — | 4/4 PNGs | 2,182 | 1,973 | 2,237 | — | 2,269 | 193.2 |
| agent-browser (12 calls) ¹ | 113 | 228 | 341 | — | 4/4 PNGs | 2,683 | 2,512 | 2,833 | — | 2,633 | 190.7 |
| agent-browser batch (1 call) | 119 | 228 | 347 | — | 4/4 PNGs | 2,714 | 2,636 | 2,775 | — | 2,590 | 190.0 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,323 | 885 | 1,408 | — | 1,699 | 189.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,576 | 1,234 | 1,620 | — | 1,695 | 187.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,997 | 1,629 | 2,145 | — | 2,396 | 190.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,925 | 1,505 | 2,142 | — | 2,354 | 188.9 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 233 | 196 | 250 | — | 16.2 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,460 | 1,190 | 1,540 | — | 2,041 | 189.8 |
| agent-browser (4 calls) | 32 | 156 | 188 | — | 100% | 2,234 | 1,671 | 2,509 | — | 2,566 | 189.4 |
| agent-browser batch (1 call) | 34 | 160 | 194 | — | 100% | 2,199 | 1,830 | 2,227 | — | 2,466 | 188.3 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,112 | 962 | 1,196 | — | 1,498 | 188.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,680 | 1,610 | 2,011 | — | 2,219 | 188.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,728 | 1,653 | 1,921 | — | 2,090 | 188.0 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,249 | 1,127 | 1,314 | — | 1,711 | 190.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,883 | 1,712 | 2,008 | — | 2,163 | 188.4 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,861 | 1,699 | 1,875 | — | 2,129 | 188.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 11.9 | 13.1 |
| console | 8.2 | 10.9 |
| screenshot #card | 177 | 213 |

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
