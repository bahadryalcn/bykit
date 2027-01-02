# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.40; commit: e5552e8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 9.4 | 7.9 | 9.6 | — | 7.4 | 6.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 9.4 | 7.4 | 9.9 | — | 8.2 | 5.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 27.3 | 23.0 | 29.3 | 2.9× | 18.9 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 33.9 | 32.4 | 40.9 | — | 31.5 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 26.4 | 22.1 | 32.2 | 2.8× | 25.9 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 15.5 | 11.0 | 17.3 | 1.6× | 8.1 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 6.6 | 6.4 | 8.3 | — | 5.6 | 5.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 6.6 | 6.2 | 8.0 | — | 5.0 | 5.6 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 10.0 | 9.4 | 11.6 | — | 7.8 | 12.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 9.9 | 9.6 | 11.0 | — | 7.6 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 9.0 | 8.6 | 9.6 | — | 6.7 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.3 | 5.1 | 5.4 | — | 3.6 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 8.9 | 8.4 | 9.1 | — | 6.7 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.3 | 8.5 | 9.4 | — | 6.7 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 13.5 | 11.9 | 20.6 | — | 12.7 | 7.9 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 13.6 | 11.9 | 20.3 | 1.0× | 12.7 | 7.8 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 9.4 | 8.4 | 9.8 | 0.7× | 7.6 | 7.9 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 15.8 | 13.7 | 21.8 | 1.2× | 14.6 | 11.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 16.7 | 15.8 | 18.9 | — | 27.7 | 8.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 10.5 | 10.0 | 12.9 | 0.6× | 10.4 | 8.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 16.8 | 16.4 | 17.2 | 1.0× | 15.1 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 14.5 | 13.5 | 14.9 | — | 12.2 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 14.5 | 13.1 | 14.7 | 1.0× | 12.3 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.4 | 8.6 | 10.0 | 0.6× | 7.6 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 25.3 | 22.4 | 25.3 | — | 21.8 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 126 | 134 | — | 100% | 33.8 | 28.2 | 39.6 | — | 25.7 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 30.4 | 28.3 | 32.9 | — | 27.4 | 12.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 32.4 | 27.6 | 33.2 | — | 30.3 | 12.9 |
| rtk summary | 7 | 117 | 124 | — | 57% | 45.6 | 40.7 | 49.3 | — | 44.2 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 21.3 | 18.4 | 23.6 | — | 19.7 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 60.2 | 52.1 | 64.8 | — | 102 | 7.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 54.0 | 48.6 | 57.6 | — | 94.6 | 6.8 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 70.4 | 66.0 | 70.5 | — | 117 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 235 | 223 | 243 | — | 232 | 17.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 208 | 180 | 211 | — | 201 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 55.9 | 44.5 | 61.1 | 1.0× | 105 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 7.5 | 6.8 | 7.8 | — | 5.8 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 6.8 | 6.4 | 7.4 | — | 5.5 | 6.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.4 | 8.4 | 10.5 | — | 7.1 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 10.0 | 8.9 | 10.9 | — | 7.5 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 8.9 | 8.3 | 9.8 | — | 6.6 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.2 | 5.1 | 5.4 | — | 3.7 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 8.9 | 8.8 | 9.1 | — | 6.6 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.0 | 8.6 | 9.6 | — | 6.8 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 20.9 | 19.5 | 21.5 | — | 28.6 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 20.7 | 19.8 | 22.5 | 1.0× | 30.3 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 16.5 | 16.2 | 17.5 | 0.8× | 26.4 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 22.9 | 21.4 | 24.3 | 1.1× | 31.7 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 32.5 | 26.0 | 33.8 | — | 57.3 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 21.2 | 19.3 | 21.7 | 0.7× | 29.2 | 8.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 27.9 | 25.2 | 28.4 | 0.9× | 34.9 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.1 | 14.1 | 16.9 | — | 14.4 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 16.8 | 13.9 | 22.1 | 1.1× | 16.5 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.2 | 9.9 | 11.4 | 0.7× | 9.1 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 26.3 | 23.4 | 28.8 | — | 24.4 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 136 | 144 | — | 100% | 42.5 | 28.8 | 51.6 | — | 34.8 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 43.2 | 35.3 | 46.4 | — | 37.4 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 48.9 | 42.6 | 53.7 | — | 50.7 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 326 | 302 | 338 | — | 319 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 26.0 | 22.3 | 33.2 | — | 23.0 | 12.7 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 116 | 124 | — | 100% | 287 | 271 | 362 | — | 316 | 36.4 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 287 | 261 | 342 | — | 307 | 36.7 |
| raw pytest | 4 | 433 | 437 | — | 100% | 279 | 263 | 310 | — | 297 | 36.3 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 119 | 125 | — | 100% | 55.8 | 50.6 | 56.3 | — | 52.3 | 20.7 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 52.6 | 50.6 | 56.0 | — | 59.3 | 20.7 |
| raw cargo test | 2 | 3,038 | 3,040 | — | 100% | 46.4 | 42.8 | 47.9 | — | 47.6 | 20.7 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 131 | 121 | 136 | — | 140 | 42.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 115 | 86.9 | 124 | — | 128 | 42.2 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 729 | 706 | 739 | — | 1,624 | 264.7 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 713 | 698 | 715 | — | 1,586 | 258.9 |
| raw tsc | 5 | 77 | 82 | — | 100% | 733 | 708 | 734 | — | 1,626 | 255.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 206 | 194 | 210 | — | 265 | 79.0 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 199 | 192 | 201 | — | 281 | 78.8 |
| raw eslint | 2 | 202 | 204 | — | 100% | 186 | 169 | 192 | — | 258 | 79.2 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 772 | 779 | — | 100% | 2,169 | 2,050 | 2,305 | — | 4,722 | 104.7 |
| rtk vitest ¹ | 5 | 67 | 72 | — | 0% | 2,545 | 2,239 | 2,576 | — | 5,233 | 102.6 |
| raw vitest | 3 | 1,513 | 1,516 | — | 100% | 2,250 | 2,093 | 2,308 | — | 4,912 | 103.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 157 | 163 | — | 100% | 1,107 | 903 | 1,154 | — | 1,878 | 126.7 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 967 | 913 | 1,058 | — | 1,783 | 123.0 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 962 | 918 | 989 | — | 1,811 | 126.3 |
| rtk jest | 3 | 1,579 | 1,582 | — | 100% | 808 | 753 | 841 | — | 1,666 | 126.3 |
| raw npm test | 2 | 752 | 754 | — | 100% | 979 | 906 | 1,098 | — | 1,826 | 127.3 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 156 | 198 | — | 4/4 PNGs | 2,310 | 2,231 | 2,466 | — | 2,326 | 190.9 |
| agent-browser (12 calls) ¹ | 113 | 236 | 349 | — | 4/4 PNGs | 2,711 | 2,695 | 2,929 | — | 2,656 | 189.7 |
| agent-browser batch (1 call) | 119 | 236 | 355 | — | 4/4 PNGs | 2,952 | 2,823 | 3,128 | — | 2,714 | 190.4 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,248 | 1,030 | 1,266 | — | 1,791 | 190.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,500 | 1,465 | 1,518 | — | 1,893 | 187.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,125 | 1,839 | 2,487 | — | 2,536 | 189.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,849 | 1,755 | 1,866 | — | 2,189 | 189.3 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 218 | 127 | 262 | — | 17.1 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,156 | 1,027 | 1,257 | — | 1,664 | 188.7 |
| agent-browser (4 calls) | 32 | 160 | 192 | — | 100% | 1,878 | 1,635 | 1,934 | — | 2,166 | 189.1 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 1,882 | 1,828 | 1,923 | — | 2,105 | 188.0 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,152 | 1,027 | 1,198 | — | 1,653 | 188.7 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,918 | 1,830 | 1,935 | — | 2,361 | 190.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,860 | 1,772 | 1,930 | — | 2,099 | 188.2 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,478 | 1,243 | 1,846 | — | 2,064 | 190.4 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,934 | 1,506 | 1,939 | — | 2,285 | 188.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,691 | 1,543 | 1,704 | — | 2,133 | 187.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 11.7 | 14.0 |
| console | 16.4 | 21.8 |
| screenshot #card | 142 | 199 |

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
