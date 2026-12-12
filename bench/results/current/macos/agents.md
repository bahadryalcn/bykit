# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.22; commit: c77e3d8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 17.7 | 16.1 | 20.4 | — | 10.1 | 5.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 18.2 | 16.0 | 18.7 | — | 9.2 | 5.6 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 25.0 | 23.2 | 32.4 | 1.4× | 18.8 | 11.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 34.6 | 30.3 | 50.3 | — | 36.2 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 25.4 | 24.6 | 69.7 | 1.4× | 30.8 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 16.5 | 16.0 | 23.8 | 0.9× | 10.5 | 4.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 15.1 | 13.3 | 17.2 | — | 12.2 | 8.1 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 14.4 | 13.3 | 17.1 | — | 12.1 | 8.1 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 13.1 | 12.1 | 14.9 | — | 10.5 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 13.0 | 10.1 | 13.6 | — | 9.2 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 12.1 | 10.3 | 14.3 | — | 8.4 | 10.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.0 | 4.9 | 5.3 | — | 3.5 | 3.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 8.5 | 8.1 | 9.4 | — | 6.8 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.2 | 8.3 | 9.9 | — | 7.1 | 10.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 18.7 | 15.6 | 24.5 | — | 14.0 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 11.7 | 11.5 | 11.8 | 0.6× | 10.6 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 18.4 | 18.0 | 18.8 | 1.0× | 16.2 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 22.1 | 17.4 | 26.1 | — | 23.1 | 8.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.2 | 11.9 | 12.2 | 0.5× | 10.5 | 8.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 18.2 | 18.0 | 20.5 | 0.8× | 17.3 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 16.4 | 15.6 | 16.9 | — | 17.6 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 8.3 | 8.1 | 8.6 | 0.5× | 6.8 | 7.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 21.2 | 20.7 | 22.9 | — | 19.3 | 11.5 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 29.9 | 28.4 | 30.9 | — | 22.0 | 12.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 26.7 | 25.9 | 27.2 | — | 23.1 | 12.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 26.5 | 25.4 | 27.3 | — | 24.5 | 12.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 41.0 | 38.8 | 44.3 | — | 38.0 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 18.3 | 18.0 | 19.8 | — | 16.4 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 58.4 | 49.6 | 70.3 | — | 110 | 7.7 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 58.3 | 48.5 | 66.4 | — | 102 | 6.3 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 78.5 | 70.8 | 84.1 | — | 126 | 13.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 245 | 232 | 356 | — | 277 | 17.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 223 | 192 | 242 | — | 224 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 62.6 | 48.0 | 67.4 | 1.1× | 118 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 19.2 | 15.9 | 25.7 | — | 17.4 | 8.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 20.4 | 18.1 | 23.5 | — | 16.3 | 8.4 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 15.0 | 13.7 | 41.5 | — | 10.9 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 17.8 | 14.1 | 37.8 | — | 11.8 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 12.4 | 10.7 | 15.9 | — | 9.5 | 10.8 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.8 | 5.6 | 6.1 | — | 4.1 | 3.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.6 | 9.8 | 10.8 | — | 7.7 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 11.1 | 9.8 | 11.4 | — | 8.1 | 10.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 31.8 | 21.7 | 33.1 | — | 32.8 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 18.2 | 17.2 | 18.8 | 0.6× | 25.8 | 8.4 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 27.7 | 24.7 | 28.7 | 0.9× | 34.9 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 42.5 | 31.0 | 43.3 | — | 63.7 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 22.9 | 21.6 | 27.0 | 0.5× | 31.4 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 33.0 | 30.6 | 35.2 | 0.8× | 42.7 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 24.9 | 17.9 | 28.4 | — | 23.4 | 8.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 10.6 | 10.0 | 11.0 | 0.4× | 8.9 | 8.5 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 27.3 | 25.2 | 27.5 | — | 24.8 | 11.5 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 164 | 172 | — | 100% | 39.2 | 29.8 | 49.4 | — | 32.6 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 39.1 | 33.2 | 45.9 | — | 36.1 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 49.9 | 44.2 | 52.0 | — | 49.7 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 293 | 278 | 328 | — | 291 | 13.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 23.5 | 22.2 | 33.6 | — | 22.5 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 145 | 153 | — | 100% | 317 | 299 | 320 | — | 310 | 36.6 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 309 | 272 | 312 | — | 304 | 36.6 |
| raw pytest | 4 | 433 | 437 | — | 100% | 309 | 282 | 312 | — | 302 | 36.2 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 147 | 153 | — | 100% | 62.8 | 56.2 | 65.2 | — | 59.0 | 20.7 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 68.4 | 52.1 | 70.0 | — | 63.3 | 20.7 |
| raw cargo test | 2 | 3,038 | 3,040 | — | 100% | 50.5 | 43.4 | 50.8 | — | 48.1 | 20.6 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 751 | 710 | 751 | — | 1,686 | 258.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 769 | 719 | 777 | — | 1,703 | 265.1 |
| raw tsc | 5 | 77 | 82 | — | 100% | 735 | 695 | 740 | — | 1,660 | 253.5 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 222 | 202 | 237 | — | 296 | 78.8 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 221 | 215 | 255 | — | 295 | 78.5 |
| raw eslint | 2 | 202 | 204 | — | 100% | 204 | 197 | 209 | — | 278 | 78.9 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 800 | 807 | — | 100% | 2,238 | 2,141 | 2,281 | — | 4,808 | 104.5 |
| rtk vitest ¹ | 5 | 67 | 72 | — | 0% | 2,178 | 2,068 | 2,216 | — | 4,793 | 102.6 |
| raw vitest | 3 | 1,513 | 1,516 | — | 100% | 2,201 | 2,153 | 2,214 | — | 4,757 | 103.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 185 | 191 | — | 100% | 966 | 897 | 969 | — | 1,769 | 126.2 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 955 | 924 | 967 | — | 1,777 | 127.0 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 945 | 919 | 1,000 | — | 1,791 | 126.1 |
| rtk jest | 3 | 1,581 | 1,584 | — | 100% | 826 | 806 | 835 | — | 1,638 | 126.6 |
| raw npm test | 2 | 752 | 754 | — | 100% | 925 | 903 | 968 | — | 1,764 | 126.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 156 | 198 | — | 4/4 PNGs | 2,145 | 1,997 | 2,168 | — | 2,165 | 192.7 |
| agent-browser (12 calls) ¹ | 113 | 236 | 349 | — | 4/4 PNGs | 2,869 | 2,430 | 2,977 | — | 2,534 | 192.4 |
| agent-browser batch (1 call) | 119 | 236 | 355 | — | 4/4 PNGs | 2,631 | 2,335 | 2,655 | — | 2,441 | 192.0 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,237 | 1,146 | 1,264 | — | 1,791 | 190.8 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,459 | 1,399 | 1,512 | — | 1,804 | 188.3 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,893 | 1,744 | 1,977 | — | 2,376 | 191.3 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,923 | 1,759 | 2,020 | — | 2,259 | 191.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 244 | 158 | 261 | — | 16.5 | 7.7 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,143 | 1,088 | 1,166 | — | 1,754 | 190.5 |
| agent-browser (4 calls) | 32 | 161 | 193 | — | 100% | 1,750 | 1,747 | 1,812 | — | 2,165 | 190.6 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 1,816 | 1,618 | 2,020 | — | 2,124 | 190.4 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,208 | 1,071 | 1,316 | — | 1,652 | 190.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,860 | 1,718 | 1,950 | — | 2,244 | 191.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,886 | 1,805 | 2,010 | — | 2,240 | 190.8 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,342 | 1,311 | 1,424 | — | 1,844 | 191.1 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,761 | 1,681 | 1,877 | — | 2,189 | 191.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,883 | 1,680 | 1,895 | — | 2,188 | 192.2 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 14.5 | 15.4 |
| console | 9.7 | 15.6 |
| screenshot #card | 162 | 207 |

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
