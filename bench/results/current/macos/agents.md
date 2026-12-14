# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.27; commit: 3f4949d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 23.1 | 19.9 | 25.3 | — | 16.8 | 6.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 19.9 | 11.5 | 21.2 | — | 10.7 | 5.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 28.9 | 25.5 | 33.0 | 1.5× | 21.7 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 48.0 | 34.6 | 57.8 | — | 42.5 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 41.1 | 24.5 | 46.7 | 2.1× | 34.6 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 19.4 | 11.5 | 21.5 | 1.0× | 10.9 | 4.6 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 14.3 | 11.9 | 17.0 | — | 11.9 | 8.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 13.2 | 12.5 | 14.2 | — | 11.5 | 8.3 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 15.7 | 12.3 | 16.9 | — | 11.5 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 15.2 | 11.1 | 16.7 | — | 10.8 | 12.2 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 12.7 | 10.5 | 14.7 | — | 9.5 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.6 | 5.5 | 6.0 | — | 3.9 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.6 | 9.1 | 10.5 | — | 7.5 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 11.1 | 9.3 | 12.3 | — | 8.2 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 24.0 | 23.0 | 31.4 | — | 17.3 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 16.9 | 12.6 | 19.2 | 0.7× | 13.6 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 23.1 | 19.7 | 25.3 | 1.0× | 19.8 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 32.6 | 27.4 | 36.6 | — | 34.5 | 8.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 20.2 | 15.4 | 25.0 | 0.6× | 17.6 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 29.7 | 24.0 | 34.4 | 0.9× | 26.3 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 23.5 | 16.7 | 31.7 | — | 27.9 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.9 | 9.1 | 11.4 | 0.4× | 8.0 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 29.1 | 26.2 | 31.4 | — | 26.2 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 33.8 | 29.1 | 36.9 | — | 27.7 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 35.3 | 30.2 | 37.5 | — | 31.2 | 12.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 40.8 | 31.7 | 46.2 | — | 33.8 | 12.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 52.0 | 46.1 | 56.9 | — | 48.2 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 24.0 | 23.8 | 24.5 | — | 21.1 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 45.6 | 41.0 | 52.0 | — | 90.6 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 57.3 | 41.6 | 59.1 | — | 83.2 | 6.6 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 69.8 | 63.6 | 70.7 | — | 115 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 239 | 230 | 263 | — | 242 | 17.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 211 | 201 | 241 | — | 215 | 13.4 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 61.1 | 39.1 | 62.4 | 1.1× | 97.6 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 14.8 | 14.0 | 15.0 | — | 12.9 | 8.8 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 14.7 | 13.5 | 15.1 | — | 12.7 | 8.7 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 10.6 | 9.8 | 11.8 | — | 8.2 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 11.7 | 10.9 | 11.9 | — | 8.7 | 13.0 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 10.4 | 9.7 | 11.3 | — | 7.3 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.2 | 4.9 | 5.4 | — | 3.5 | 4.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.4 | 8.9 | 10.7 | — | 7.5 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.3 | 8.7 | 9.7 | — | 6.9 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 29.8 | 27.5 | 30.2 | — | 29.8 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 17.2 | 15.3 | 17.5 | 0.6× | 24.2 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 25.3 | 23.8 | 27.7 | 0.8× | 33.7 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 37.9 | 29.6 | 41.7 | — | 52.4 | 9.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 20.8 | 20.1 | 21.9 | 0.5× | 27.1 | 8.9 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 28.9 | 26.5 | 29.8 | 0.8× | 35.0 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 16.9 | 16.5 | 22.1 | — | 21.8 | 8.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.6 | 9.8 | 10.9 | 0.6× | 8.6 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 25.4 | 23.9 | 26.4 | — | 23.2 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 164 | 172 | — | 100% | 41.6 | 35.8 | 45.7 | — | 35.1 | 12.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 39.5 | 37.1 | 45.1 | — | 39.4 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 55.2 | 40.1 | 57.6 | — | 52.8 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 357 | 298 | 381 | — | 341 | 13.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 33.1 | 23.3 | 38.8 | — | 27.7 | 12.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 144 | 152 | — | 100% | 357 | 291 | 385 | — | 334 | 36.9 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 301 | 271 | 342 | — | 322 | 37.2 |
| raw pytest | 4 | 430 | 434 | — | 100% | 356 | 301 | 399 | — | 342 | 37.1 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 148 | 154 | — | 100% | 51.3 | 43.4 | 57.9 | — | 45.9 | 20.7 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 48.8 | 42.3 | 50.3 | — | 51.5 | 20.7 |
| raw cargo test | 2 | 3,035 | 3,037 | — | 100% | 41.6 | 33.4 | 43.5 | — | 40.1 | 20.7 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 915 | 789 | 1,101 | — | 1,977 | 251.9 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 959 | 708 | 974 | — | 1,887 | 261.2 |
| raw tsc | 5 | 77 | 82 | — | 100% | 877 | 828 | 894 | — | 1,880 | 258.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 212 | 194 | 223 | — | 271 | 79.1 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 225 | 189 | 236 | — | 281 | 78.5 |
| raw eslint | 2 | 193 | 195 | — | 100% | 190 | 176 | 217 | — | 267 | 79.9 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 790 | 797 | — | 100% | 2,822 | 2,742 | 2,899 | — | 6,016 | 104.4 |
| rtk vitest ¹ | 5 | 64 | 69 | — | 0% | 2,867 | 2,811 | 2,875 | — | 6,037 | 102.6 |
| raw vitest | 3 | 1,501 | 1,504 | — | 100% | 2,812 | 2,794 | 2,981 | — | 5,975 | 103.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 1,346 | 1,145 | 1,373 | — | 2,294 | 126.6 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,278 | 1,035 | 1,333 | — | 2,253 | 126.2 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 1,405 | 1,213 | 1,479 | — | 2,412 | 125.8 |
| rtk jest | 3 | 1,569 | 1,572 | — | 100% | 1,179 | 997 | 1,288 | — | 2,187 | 125.7 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,333 | 1,148 | 1,445 | — | 2,305 | 126.5 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 153 | 195 | — | 4/4 PNGs | 2,751 | 2,257 | 2,875 | — | 2,851 | 192.1 |
| agent-browser (12 calls) ¹ | 113 | 224 | 337 | — | 4/4 PNGs | 3,311 | 2,775 | 3,542 | — | 3,533 | 191.9 |
| agent-browser batch (1 call) | 119 | 224 | 343 | — | 4/4 PNGs | 3,631 | 3,049 | 3,741 | — | 3,859 | 192.0 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,790 | 1,529 | 1,790 | — | 2,588 | 190.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,901 | 1,803 | 2,253 | — | 2,520 | 187.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,396 | 1,959 | 2,402 | — | 3,110 | 192.4 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 2,396 | 2,125 | 2,429 | — | 3,015 | 192.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 229 | 178 | 230 | — | 23.4 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,795 | 1,472 | 2,292 | — | 2,618 | 190.0 |
| agent-browser (4 calls) | 32 | 156 | 188 | — | 100% | 2,503 | 2,072 | 2,669 | — | 3,315 | 191.0 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 2,341 | 2,232 | 2,696 | — | 3,009 | 189.9 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,571 | 1,426 | 1,734 | — | 2,274 | 190.1 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 2,555 | 2,197 | 2,863 | — | 3,224 | 190.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 2,395 | 2,085 | 2,522 | — | 3,190 | 189.8 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 2,091 | 1,688 | 2,148 | — | 2,642 | 192.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 2,414 | 2,031 | 2,927 | — | 3,130 | 192.0 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 2,370 | 2,135 | 2,537 | — | 2,882 | 191.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 14.9 | 16.4 |
| console | 17.4 | 24.6 |
| screenshot #card | 150 | 195 |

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
