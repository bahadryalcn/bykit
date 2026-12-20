# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.33; commit: 72bbac9; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 159.0.8154.59
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 12.9 | 10.0 | 13.9 | — | 15.2 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 14.1 | 11.7 | 15.5 | — | 11.4 | 5.6 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 36.6 | 27.0 | 43.4 | 2.6× | 26.2 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 48.8 | 41.0 | 58.2 | — | 46.3 | 13.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 34.4 | 31.6 | 42.0 | 2.4× | 33.7 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 22.9 | 16.9 | 28.5 | 1.6× | 12.5 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 8.9 | 7.5 | 11.1 | — | 6.6 | 5.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 9.3 | 7.7 | 11.8 | — | 6.9 | 5.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 13.2 | 11.0 | 14.3 | — | 9.9 | 12.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 13.0 | 12.2 | 15.4 | — | 10.6 | 12.0 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 15.0 | 11.8 | 15.1 | — | 11.1 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 7.2 | 6.3 | 7.7 | — | 5.1 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 12.1 | 11.5 | 12.9 | — | 9.3 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 12.7 | 11.6 | 15.8 | — | 10.2 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 18.0 | 16.6 | 18.9 | — | 15.3 | 7.8 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 17.7 | 16.6 | 19.3 | 1.0× | 15.7 | 7.8 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 11.9 | 10.9 | 12.9 | 0.7× | 10.0 | 7.8 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 21.6 | 20.2 | 21.9 | 1.2× | 18.3 | 11.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 23.4 | 18.8 | 30.5 | — | 31.5 | 8.0 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 15.3 | 12.5 | 27.2 | 0.7× | 14.4 | 8.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 23.2 | 21.1 | 34.7 | 1.0× | 22.7 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 18.3 | 16.7 | 22.3 | — | 17.1 | 7.9 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 18.0 | 17.3 | 18.6 | 1.0× | 15.5 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 12.3 | 10.9 | 12.4 | 0.7× | 10.0 | 7.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 31.9 | 29.9 | 33.1 | — | 29.0 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 40.3 | 37.8 | 44.8 | — | 32.5 | 12.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 40.1 | 39.3 | 44.8 | — | 36.6 | 12.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 39.6 | 37.2 | 45.6 | — | 38.8 | 12.8 |
| rtk summary | 7 | 117 | 124 | — | 57% | 59.6 | 53.0 | 71.3 | — | 57.0 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 30.9 | 26.8 | 31.3 | — | 25.6 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 68.8 | 64.8 | 80.2 | — | 128 | 7.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 60.8 | 55.1 | 70.1 | — | 112 | 6.5 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 79.8 | 72.1 | 96.3 | — | 144 | 13.4 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 302 | 289 | 379 | — | 326 | 17.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 265 | 257 | 350 | — | 291 | 13.4 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 67.9 | 58.8 | 69.8 | 1.1× | 122 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 9.8 | 8.4 | 10.2 | — | 7.3 | 6.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.0 | 8.9 | 11.7 | — | 8.0 | 6.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 14.0 | 11.7 | 15.7 | — | 10.4 | 12.5 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 14.4 | 12.8 | 16.0 | — | 11.8 | 12.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 14.6 | 12.3 | 15.1 | — | 11.0 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 11.3 | 9.8 | 12.1 | — | 7.6 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 19.6 | 18.3 | 20.3 | — | 14.8 | 11.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 18.8 | 17.6 | 20.3 | — | 14.5 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 26.3 | 24.0 | 26.6 | — | 34.2 | 8.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 25.3 | 24.2 | 27.7 | 1.0× | 33.7 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 20.7 | 19.1 | 22.7 | 0.8× | 30.5 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 30.4 | 28.5 | 31.9 | 1.2× | 38.7 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 36.1 | 30.3 | 40.3 | — | 66.0 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 27.0 | 24.2 | 28.0 | 0.7× | 36.0 | 8.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 35.1 | 33.0 | 36.1 | 1.0× | 43.1 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 23.9 | 18.8 | 27.4 | — | 21.6 | 8.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 24.3 | 20.5 | 31.4 | 1.0× | 23.5 | 8.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 17.5 | 12.3 | 19.2 | 0.7× | 13.8 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 39.2 | 33.5 | 43.7 | — | 36.3 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 46.2 | 41.3 | 52.0 | — | 37.6 | 12.7 |
| rtk test | 7 | 127 | 134 | — | 14% | 44.2 | 40.6 | 44.5 | — | 40.6 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 51.8 | 50.1 | 53.1 | — | 54.1 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 336 | 324 | 353 | — | 336 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 29.7 | 28.2 | 30.8 | — | 27.1 | 12.7 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 145 | 153 | — | 100% | 372 | 338 | 497 | — | 403 | 36.6 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 395 | 354 | 430 | — | 397 | 36.7 |
| raw pytest | 4 | 432 | 436 | — | 100% | 380 | 357 | 461 | — | 405 | 36.4 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 148 | 154 | — | 100% | 67.5 | 61.6 | 71.6 | — | 65.3 | 20.6 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 67.4 | 65.5 | 68.0 | — | 72.2 | 20.6 |
| raw cargo test | 2 | 3,037 | 3,039 | — | 100% | 54.0 | 51.0 | 55.6 | — | 55.4 | 20.6 |

#### TypeScript: tsrs on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 149 | 139 | 156 | — | 157 | 42.0 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 144 | 132 | 145 | — | 153 | 42.1 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,037 | 857 | 1,051 | — | 1,994 | 253.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 969 | 839 | 1,208 | — | 2,107 | 248.7 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,085 | 835 | 1,214 | — | 2,028 | 253.3 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 260 | 242 | 310 | — | 344 | 78.8 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 271 | 255 | 280 | — | 343 | 78.6 |
| raw eslint | 2 | 199 | 201 | — | 100% | 268 | 250 | 269 | — | 341 | 79.1 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 796 | 803 | — | 100% | 2,852 | 2,690 | 2,894 | — | 5,953 | 104.4 |
| rtk vitest ¹ | 5 | 66 | 71 | — | 0% | 2,803 | 2,720 | 3,132 | — | 6,064 | 102.2 |
| raw vitest | 3 | 1,509 | 1,512 | — | 100% | 2,897 | 2,447 | 2,972 | — | 6,011 | 101.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 1,480 | 1,152 | 1,619 | — | 2,574 | 126.4 |
| rtk npm test | 4 | 735 | 739 | — | 100% | 1,238 | 1,187 | 1,357 | — | 2,412 | 126.4 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 1,448 | 1,317 | 1,494 | — | 2,502 | 126.1 |
| rtk jest | 3 | 1,576 | 1,579 | — | 100% | 1,338 | 950 | 1,475 | — | 2,340 | 126.2 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,323 | 1,032 | 1,343 | — | 2,229 | 126.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 155 | 197 | — | 4/4 PNGs | 2,505 | 2,242 | 2,508 | — | 2,640 | 190.5 |
| agent-browser (12 calls) ¹ | 113 | 232 | 345 | — | 4/4 PNGs | 2,957 | 2,918 | 3,287 | — | 3,398 | 189.7 |
| agent-browser batch (1 call) | 119 | 232 | 351 | — | 4/4 PNGs | 2,927 | 2,882 | 3,193 | — | 2,944 | 189.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,470 | 1,272 | 1,620 | — | 2,191 | 188.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,858 | 1,553 | 1,874 | — | 2,370 | 187.0 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,309 | 2,202 | 2,353 | — | 2,841 | 189.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 2,290 | 2,087 | 2,341 | — | 2,910 | 188.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 229 | 129 | 246 | — | 17.8 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,516 | 1,355 | 1,535 | — | 2,169 | 188.4 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 2,232 | 2,191 | 2,316 | — | 2,889 | 190.5 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 2,208 | 2,024 | 2,281 | — | 2,617 | 187.8 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,414 | 1,192 | 1,545 | — | 2,116 | 188.7 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 2,423 | 2,080 | 2,517 | — | 3,044 | 188.3 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 2,230 | 2,018 | 2,424 | — | 2,885 | 189.4 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,597 | 1,350 | 1,620 | — | 2,105 | 188.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 2,160 | 2,096 | 2,163 | — | 2,606 | 188.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 2,182 | 1,957 | 2,235 | — | 2,615 | 188.3 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 16.6 | 16.4 |
| console | 13.5 | 17.5 |
| screenshot #card | 178 | 218 |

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
