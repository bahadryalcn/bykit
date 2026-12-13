# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.24; commit: 7d43b0f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 19.1 | 13.9 | 21.7 | — | 10.7 | 6.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 18.8 | 15.9 | 31.6 | — | 8.9 | 5.8 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 25.5 | 23.5 | 33.8 | 1.4× | 16.7 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 38.3 | 32.9 | 51.0 | — | 34.2 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 28.3 | 25.0 | 28.6 | 1.5× | 25.3 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 16.0 | 10.4 | 20.0 | 0.9× | 9.1 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 11.8 | 11.0 | 12.0 | — | 9.6 | 8.3 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 11.2 | 10.8 | 13.6 | — | 10.3 | 8.4 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 9.8 | 9.0 | 11.0 | — | 7.6 | 12.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 9.9 | 9.0 | 10.9 | — | 7.6 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 9.7 | 9.1 | 10.5 | — | 7.2 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.3 | 4.8 | 5.7 | — | 3.6 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.6 | 8.7 | 10.3 | — | 7.2 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 8.7 | 7.9 | 10.2 | — | 6.8 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 20.4 | 17.0 | 31.7 | — | 15.4 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 12.0 | 10.8 | 14.1 | 0.6× | 11.8 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 18.1 | 16.9 | 19.2 | 0.9× | 16.5 | 11.0 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 20.6 | 17.5 | 29.1 | — | 23.7 | 8.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.9 | 12.1 | 13.5 | 0.6× | 11.2 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 20.5 | 18.1 | 21.3 | 1.0× | 18.1 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 22.6 | 16.5 | 28.7 | — | 23.0 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.9 | 8.1 | 14.8 | 0.4× | 9.7 | 7.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 29.1 | 20.7 | 38.1 | — | 26.6 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 31.6 | 27.3 | 33.8 | — | 25.3 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 36.3 | 23.9 | 47.2 | — | 29.2 | 12.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 28.7 | 24.5 | 34.5 | — | 28.0 | 12.9 |
| rtk summary | 7 | 117 | 124 | — | 57% | 47.1 | 43.8 | 65.4 | — | 49.1 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 20.9 | 16.9 | 29.1 | — | 20.3 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 52.7 | 37.0 | 57.8 | — | 98.1 | 7.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 47.0 | 42.4 | 62.2 | — | 95.7 | 6.5 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 65.6 | 52.4 | 84.3 | — | 115 | 13.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 281 | 220 | 347 | — | 284 | 17.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 209 | 201 | 246 | — | 213 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 43.2 | 33.4 | 63.9 | 0.9× | 84.5 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 12.4 | 12.1 | 12.9 | — | 10.9 | 8.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.5 | 12.3 | 12.8 | — | 11.0 | 8.7 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.9 | 8.4 | 9.2 | — | 6.8 | 12.5 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.0 | 8.8 | 9.5 | — | 7.0 | 12.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 8.4 | 7.9 | 8.6 | — | 6.1 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 4.7 | 4.4 | 4.7 | — | 3.2 | 3.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 7.7 | 7.6 | 7.8 | — | 6.1 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 7.8 | 7.4 | 8.2 | — | 6.0 | 10.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 26.9 | 22.8 | 30.9 | — | 22.7 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 13.8 | 12.8 | 13.9 | 0.5× | 18.5 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 20.2 | 18.9 | 25.2 | 0.8× | 26.7 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 27.6 | 25.2 | 29.9 | — | 43.8 | 9.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 18.2 | 17.7 | 18.4 | 0.7× | 23.2 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 23.8 | 23.5 | 25.3 | 0.9× | 28.3 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 17.4 | 16.3 | 18.0 | — | 17.6 | 8.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.2 | 8.0 | 8.5 | 0.5× | 6.9 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 20.1 | 19.8 | 20.3 | — | 18.2 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 29.6 | 25.0 | 32.5 | — | 23.4 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 29.5 | 27.2 | 31.0 | — | 27.0 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 32.2 | 31.7 | 33.6 | — | 33.9 | 13.9 |
| rtk summary | 7 | 127 | 134 | — | 57% | 245 | 243 | 249 | — | 246 | 13.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 18.7 | 18.3 | 20.0 | — | 17.0 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 147 | 155 | — | 100% | 285 | 233 | 289 | — | 280 | 36.2 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 248 | 222 | 263 | — | 256 | 36.8 |
| raw pytest | 4 | 432 | 436 | — | 100% | 272 | 217 | 279 | — | 251 | 36.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 148 | 154 | — | 100% | 47.4 | 43.8 | 58.7 | — | 48.1 | 20.7 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 50.3 | 46.5 | 51.6 | — | 55.0 | 20.7 |
| raw cargo test | 2 | 3,037 | 3,039 | — | 100% | 39.5 | 34.6 | 40.4 | — | 39.3 | 20.7 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 794 | 740 | 826 | — | 1,748 | 258.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 689 | 618 | 704 | — | 1,596 | 258.5 |
| raw tsc | 5 | 77 | 82 | — | 100% | 723 | 676 | 729 | — | 1,618 | 252.3 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 205 | 191 | 208 | — | 274 | 79.5 |
| rtk lint eslint | 5 | 112 | 117 | — | 100% | 209 | 189 | 259 | — | 287 | 78.5 |
| raw eslint | 2 | 199 | 201 | — | 100% | 193 | 184 | 195 | — | 268 | 78.9 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 797 | 804 | — | 100% | 2,372 | 2,183 | 2,381 | — | 5,049 | 104.6 |
| rtk vitest ¹ | 5 | 66 | 71 | — | 0% | 2,227 | 2,173 | 2,294 | — | 4,952 | 102.6 |
| raw vitest | 3 | 1,509 | 1,512 | — | 100% | 2,308 | 2,118 | 2,452 | — | 5,020 | 103.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 1,015 | 1,002 | 1,112 | — | 2,001 | 126.6 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,031 | 940 | 1,116 | — | 1,921 | 125.5 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 1,124 | 948 | 1,131 | — | 1,952 | 126.1 |
| rtk jest | 3 | 1,576 | 1,579 | — | 100% | 817 | 776 | 823 | — | 1,699 | 126.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,128 | 974 | 1,219 | — | 2,093 | 126.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 155 | 197 | — | 4/4 PNGs | 2,541 | 2,292 | 2,551 | — | 2,431 | 191.8 |
| agent-browser (12 calls) ¹ | 113 | 232 | 345 | — | 4/4 PNGs | 2,896 | 2,711 | 3,000 | — | 2,959 | 192.3 |
| agent-browser batch (1 call) | 119 | 232 | 351 | — | 4/4 PNGs | 2,902 | 2,572 | 3,094 | — | 2,983 | 192.5 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,262 | 890 | 1,286 | — | 1,698 | 190.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,562 | 1,092 | 1,654 | — | 1,836 | 189.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,737 | 1,588 | 2,123 | — | 2,244 | 191.9 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,826 | 1,420 | 1,836 | — | 2,007 | 191.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 229 | 161 | 238 | — | 14.2 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,522 | 1,311 | 1,786 | — | 2,296 | 190.4 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 2,347 | 2,123 | 2,391 | — | 2,962 | 189.8 |
| agent-browser batch (1 call) | 34 | 160 | 194 | — | 100% | 2,322 | 2,104 | 2,588 | — | 2,836 | 190.2 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 997 | 922 | 1,116 | — | 1,554 | 190.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,819 | 1,540 | 1,843 | — | 2,139 | 191.4 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,810 | 1,423 | 1,842 | — | 1,987 | 190.6 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,631 | 1,101 | 1,692 | — | 2,223 | 190.7 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 2,287 | 1,501 | 2,356 | — | 2,755 | 190.1 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 2,172 | 1,868 | 2,201 | — | 2,752 | 191.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 14.3 | 14.4 |
| console | 9.1 | 12.5 |
| screenshot #card | 156 | 213 |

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
