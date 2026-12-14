# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.25; commit: 65d469f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 20.1 | 13.0 | 22.3 | — | 11.9 | 6.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 17.6 | 16.8 | 20.6 | — | 9.5 | 5.8 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 29.4 | 20.4 | 29.9 | 1.7× | 18.3 | 11.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 45.1 | 29.8 | 49.5 | — | 37.6 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 31.2 | 24.8 | 33.6 | 1.8× | 27.2 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 19.2 | 16.0 | 23.5 | 1.1× | 10.6 | 4.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 11.1 | 10.7 | 11.4 | — | 9.3 | 8.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 11.0 | 10.4 | 11.5 | — | 9.4 | 8.2 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 9.3 | 8.8 | 9.4 | — | 7.2 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 9.1 | 8.9 | 9.3 | — | 7.1 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 8.2 | 7.8 | 9.0 | — | 6.5 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.5 | 5.2 | 6.2 | — | 3.7 | 3.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.5 | 8.8 | 15.7 | — | 7.6 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 10.5 | 8.7 | 12.4 | — | 7.4 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 25.0 | 17.4 | 28.0 | — | 14.2 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 13.2 | 12.3 | 14.4 | 0.5× | 11.1 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 19.6 | 17.6 | 20.6 | 0.8× | 16.4 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 29.9 | 18.7 | 32.2 | — | 27.6 | 8.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 14.5 | 12.3 | 15.1 | 0.5× | 12.1 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 22.9 | 18.4 | 23.6 | 0.8× | 19.2 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 17.6 | 17.1 | 31.5 | — | 23.8 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.0 | 8.8 | 11.5 | 0.6× | 8.4 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 25.8 | 22.9 | 30.3 | — | 23.1 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 154 | 162 | — | 100% | 37.0 | 29.1 | 37.7 | — | 28.4 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 34.2 | 30.6 | 38.1 | — | 30.5 | 12.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 33.0 | 31.3 | 35.4 | — | 31.3 | 12.9 |
| rtk summary | 7 | 117 | 124 | — | 57% | 46.9 | 43.5 | 50.8 | — | 42.9 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 23.3 | 21.8 | 27.8 | — | 21.2 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 49.4 | 35.8 | 52.0 | — | 83.2 | 7.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 44.0 | 41.9 | 50.6 | — | 77.3 | 6.5 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 57.6 | 53.0 | 69.7 | — | 92.8 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 230 | 226 | 241 | — | 230 | 17.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 193 | 175 | 213 | — | 196 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 48.8 | 43.0 | 54.0 | 1.1× | 77.8 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 16.5 | 14.6 | 17.9 | — | 14.3 | 8.6 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 16.0 | 13.9 | 18.5 | — | 13.9 | 8.6 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 11.5 | 10.5 | 11.8 | — | 8.6 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 12.2 | 11.3 | 13.6 | — | 9.5 | 12.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 11.3 | 9.9 | 11.7 | — | 8.4 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.3 | 4.9 | 5.7 | — | 3.5 | 3.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.2 | 8.4 | 14.1 | — | 7.6 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.6 | 8.3 | 12.7 | — | 6.9 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 25.1 | 15.9 | 28.7 | — | 21.8 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 13.5 | 11.9 | 15.9 | 0.5× | 18.9 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 20.4 | 19.4 | 25.0 | 0.8× | 27.4 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 27.5 | 24.5 | 28.3 | — | 44.5 | 9.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 19.0 | 18.4 | 20.0 | 0.7× | 25.2 | 8.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 26.1 | 24.2 | 26.5 | 1.0× | 30.6 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 16.8 | 16.3 | 22.6 | — | 19.8 | 8.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.7 | 9.5 | 9.9 | 0.6× | 7.9 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 23.4 | 23.0 | 24.1 | — | 21.4 | 11.5 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 33.9 | 30.5 | 44.1 | — | 28.3 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 33.3 | 30.3 | 38.9 | — | 32.7 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 39.2 | 35.1 | 40.5 | — | 40.3 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 279 | 263 | 284 | — | 275 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 23.0 | 20.6 | 24.3 | — | 19.9 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 146 | 154 | — | 100% | 281 | 253 | 307 | — | 281 | 36.9 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 284 | 256 | 304 | — | 292 | 36.6 |
| raw pytest | 4 | 431 | 435 | — | 100% | 272 | 264 | 297 | — | 279 | 36.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 148 | 154 | — | 100% | 43.3 | 40.0 | 44.1 | — | 36.4 | 20.6 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 39.7 | 37.8 | 41.4 | — | 42.4 | 20.7 |
| raw cargo test | 2 | 3,036 | 3,038 | — | 100% | 31.8 | 29.4 | 33.5 | — | 32.1 | 20.6 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 729 | 573 | 750 | — | 1,501 | 261.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 724 | 544 | 761 | — | 1,519 | 258.0 |
| raw tsc | 5 | 77 | 82 | — | 100% | 740 | 590 | 746 | — | 1,500 | 246.6 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 259 | 226 | 260 | — | 315 | 79.0 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 262 | 220 | 288 | — | 335 | 78.4 |
| raw eslint | 2 | 196 | 198 | — | 100% | 245 | 202 | 254 | — | 314 | 79.0 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 792 | 799 | — | 100% | 2,078 | 1,944 | 2,563 | — | 4,874 | 104.5 |
| rtk vitest ¹ | 5 | 65 | 70 | — | 0% | 1,976 | 1,696 | 2,575 | — | 4,686 | 102.6 |
| raw vitest | 3 | 1,505 | 1,508 | — | 100% | 1,902 | 1,683 | 2,511 | — | 4,624 | 103.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 908 | 686 | 1,056 | — | 1,548 | 125.9 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 834 | 662 | 1,017 | — | 1,560 | 126.2 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 930 | 702 | 973 | — | 1,567 | 126.5 |
| rtk jest | 3 | 1,575 | 1,578 | — | 100% | 781 | 585 | 782 | — | 1,313 | 126.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,056 | 778 | 1,100 | — | 1,673 | 126.4 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 154 | 196 | — | 4/4 PNGs | 1,918 | 1,797 | 2,082 | — | 2,031 | 192.4 |
| agent-browser (12 calls) ¹ | 113 | 228 | 341 | — | 4/4 PNGs | 2,355 | 2,278 | 2,539 | — | 2,280 | 193.1 |
| agent-browser batch (1 call) | 119 | 228 | 347 | — | 4/4 PNGs | 2,597 | 2,177 | 2,634 | — | 2,200 | 192.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 955 | 937 | 961 | — | 1,320 | 190.1 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,302 | 974 | 1,353 | — | 1,580 | 188.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,745 | 1,583 | 1,753 | — | 2,000 | 192.8 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,713 | 1,266 | 1,758 | — | 1,848 | 190.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 228 | 116 | 238 | — | 13.0 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 938 | 897 | 966 | — | 1,379 | 190.6 |
| agent-browser (4 calls) | 32 | 154 | 186 | — | 100% | 1,760 | 1,501 | 1,820 | — | 1,904 | 190.0 |
| agent-browser batch (1 call) | 34 | 155 | 189 | — | 100% | 1,472 | 1,309 | 1,519 | — | 1,739 | 191.4 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,044 | 902 | 1,413 | — | 1,539 | 191.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,609 | 1,552 | 1,934 | — | 2,027 | 190.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,833 | 1,625 | 1,870 | — | 2,100 | 191.8 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,264 | 1,203 | 1,269 | — | 1,780 | 190.6 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,812 | 1,753 | 1,886 | — | 2,298 | 190.7 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,837 | 1,669 | 1,840 | — | 2,162 | 192.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 12.9 | 14.2 |
| console | 8.2 | 10.6 |
| screenshot #card | 153 | 210 |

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
