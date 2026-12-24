# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.35; commit: 39cd9e3; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 7.3 | 7.1 | 8.4 | — | 8.1 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 8.2 | 7.8 | 9.2 | — | 6.6 | 5.6 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 23.7 | 19.7 | 25.2 | 2.9× | 14.2 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 28.6 | 27.5 | 31.7 | — | 25.5 | 13.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 24.3 | 22.6 | 25.0 | 3.0× | 21.7 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 15.0 | 9.8 | 16.6 | 1.8× | 7.2 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 5.8 | 5.7 | 5.9 | — | 4.3 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 5.9 | 5.5 | 6.1 | — | 4.2 | 5.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.9 | 8.6 | 9.3 | — | 6.8 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 9.0 | 8.7 | 9.2 | — | 6.7 | 12.2 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 8.2 | 8.0 | 8.3 | — | 6.1 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 4.7 | 4.6 | 4.8 | — | 3.2 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 8.0 | 7.9 | 8.3 | — | 6.1 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 8.1 | 7.6 | 8.3 | — | 6.0 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 15.1 | 15.0 | 15.3 | — | 13.1 | 8.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 15.1 | 14.8 | 15.2 | 1.0× | 13.1 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 11.3 | 11.0 | 11.4 | 0.7× | 9.5 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 17.9 | 17.6 | 18.0 | 1.2× | 15.4 | 11.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 16.6 | 16.3 | 17.1 | — | 21.8 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.1 | 11.7 | 12.5 | 0.7× | 10.3 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 18.6 | 16.7 | 18.9 | 1.1× | 15.9 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.2 | 12.0 | 12.3 | — | 10.3 | 8.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.2 | 11.8 | 12.3 | 1.0× | 10.3 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.1 | 8.0 | 8.3 | 0.7× | 6.5 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 21.2 | 20.5 | 21.8 | — | 18.7 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 152 | 160 | — | 100% | 29.7 | 24.9 | 31.5 | — | 22.2 | 12.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 27.3 | 26.5 | 28.6 | — | 24.4 | 12.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 26.9 | 26.6 | 27.6 | — | 25.2 | 12.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 41.4 | 40.3 | 42.5 | — | 38.5 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 19.0 | 18.5 | 19.3 | — | 16.7 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 37.8 | 35.3 | 45.0 | — | 67.1 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 43.7 | 30.5 | 45.8 | — | 66.5 | 6.7 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 56.9 | 48.2 | 60.7 | — | 84.2 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 237 | 210 | 292 | — | 244 | 17.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 195 | 187 | 211 | — | 200 | 13.4 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 44.9 | 34.4 | 48.0 | 1.0× | 76.8 | 4.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 7.1 | 6.8 | 7.2 | — | 5.4 | 6.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 7.2 | 6.8 | 7.3 | — | 5.4 | 6.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.5 | 9.0 | 10.2 | — | 7.4 | 12.7 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 10.0 | 9.6 | 10.5 | — | 7.8 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 8.8 | 8.5 | 8.9 | — | 6.5 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.0 | 4.7 | 5.1 | — | 3.4 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 8.3 | 8.0 | 8.5 | — | 6.2 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 8.4 | 8.0 | 8.6 | — | 6.2 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 17.1 | 16.7 | 17.2 | — | 20.1 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 17.2 | 16.8 | 18.0 | 1.0× | 20.5 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 13.3 | 13.0 | 13.6 | 0.8× | 16.9 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 19.6 | 19.1 | 20.0 | 1.1× | 22.4 | 11.0 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 25.3 | 24.5 | 25.8 | — | 43.8 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 17.6 | 17.0 | 17.7 | 0.7× | 20.9 | 8.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 24.6 | 23.8 | 25.4 | 1.0× | 27.5 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 12.9 | 12.6 | 12.9 | — | 11.7 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 12.8 | 12.5 | 13.2 | 1.0× | 11.8 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.7 | 8.5 | 8.8 | 0.7× | 7.1 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 22.3 | 21.8 | 23.2 | — | 20.2 | 11.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 162 | 170 | — | 100% | 35.5 | 30.5 | 36.7 | — | 27.9 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 32.0 | 31.3 | 32.5 | — | 29.4 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 36.9 | 35.8 | 37.9 | — | 38.4 | 13.9 |
| rtk summary | 7 | 127 | 134 | — | 57% | 276 | 266 | 284 | — | 269 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 22.2 | 21.3 | 22.8 | — | 19.7 | 12.7 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 142 | 150 | — | 100% | 286 | 262 | 321 | — | 286 | 36.5 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 276 | 252 | 280 | — | 273 | 36.8 |
| raw pytest | 4 | 432 | 436 | — | 100% | 260 | 249 | 265 | — | 258 | 36.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 145 | 151 | — | 100% | 45.4 | 45.0 | 48.8 | — | 39.4 | 20.7 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 43.7 | 42.8 | 44.0 | — | 45.8 | 20.7 |
| raw cargo test | 2 | 3,037 | 3,039 | — | 100% | 33.7 | 32.6 | 35.3 | — | 34.3 | 20.7 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 108 | 99.0 | 108 | — | 107 | 42.1 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 97.7 | 87.1 | 98.2 | — | 102 | 42.1 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 557 | 549 | 566 | — | 1,145 | 247.2 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 557 | 545 | 558 | — | 1,152 | 247.4 |
| raw tsc | 5 | 77 | 82 | — | 100% | 545 | 542 | 548 | — | 1,136 | 246.5 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 180 | 167 | 183 | — | 214 | 79.1 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 178 | 164 | 181 | — | 221 | 78.7 |
| raw eslint | 2 | 199 | 201 | — | 100% | 165 | 164 | 169 | — | 209 | 79.0 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 794 | 801 | — | 100% | 1,655 | 1,634 | 1,669 | — | 3,479 | 104.5 |
| rtk vitest ¹ | 5 | 66 | 71 | — | 0% | 1,682 | 1,615 | 1,692 | — | 3,442 | 102.4 |
| raw vitest | 3 | 1,509 | 1,512 | — | 100% | 1,634 | 1,626 | 1,746 | — | 3,510 | 103.8 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 183 | 189 | — | 100% | 717 | 713 | 727 | — | 1,309 | 126.5 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 721 | 700 | 726 | — | 1,298 | 126.2 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 717 | 697 | 721 | — | 1,262 | 126.0 |
| rtk jest | 3 | 1,577 | 1,580 | — | 100% | 601 | 551 | 697 | — | 1,155 | 126.5 |
| raw npm test | 2 | 752 | 754 | — | 100% | 737 | 666 | 823 | — | 1,302 | 126.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 155 | 197 | — | 4/4 PNGs | 1,861 | 1,692 | 1,907 | — | 1,594 | 190.7 |
| agent-browser (12 calls) ¹ | 113 | 232 | 345 | — | 4/4 PNGs | 2,222 | 2,169 | 2,264 | — | 1,984 | 190.2 |
| agent-browser batch (1 call) | 119 | 232 | 351 | — | 4/4 PNGs | 2,433 | 2,229 | 2,542 | — | 1,985 | 189.6 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 873 | 831 | 950 | — | 1,272 | 190.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,187 | 1,123 | 1,201 | — | 1,366 | 187.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,505 | 1,359 | 1,533 | — | 1,696 | 190.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,499 | 1,432 | 1,620 | — | 1,648 | 190.3 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 159 | 124 | 183 | — | 11.3 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 883 | 752 | 942 | — | 1,285 | 188.4 |
| agent-browser (4 calls) | 32 | 156 | 188 | — | 100% | 1,497 | 1,366 | 1,565 | — | 1,669 | 187.8 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 1,499 | 1,324 | 1,525 | — | 1,572 | 188.0 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 856 | 823 | 868 | — | 1,190 | 188.9 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,491 | 1,427 | 1,503 | — | 1,585 | 188.1 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,547 | 1,485 | 1,644 | — | 1,620 | 188.4 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,001 | 869 | 1,002 | — | 1,386 | 191.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,493 | 1,374 | 1,521 | — | 1,610 | 188.4 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,515 | 1,409 | 1,627 | — | 1,585 | 189.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 10.8 | 12.2 |
| console | 7.9 | 10.1 |
| screenshot #card | 175 | 187 |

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
