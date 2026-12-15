# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.28; commit: 9d40e5b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 21.1 | 17.9 | 25.2 | — | 13.7 | 6.4 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 22.2 | 16.0 | 24.9 | — | 12.8 | 5.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 33.7 | 28.7 | 36.0 | 1.5× | 24.1 | 11.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 44.1 | 34.2 | 48.9 | — | 41.2 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 35.1 | 32.2 | 66.9 | 1.6× | 36.9 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 18.8 | 16.6 | 19.4 | 0.9× | 10.4 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 7.6 | 7.1 | 7.8 | — | 5.7 | 5.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 8.0 | 7.4 | 8.2 | — | 6.1 | 5.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 11.3 | 9.8 | 12.7 | — | 9.2 | 12.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 12.0 | 10.7 | 12.3 | — | 9.1 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 11.5 | 10.3 | 11.7 | — | 8.7 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.5 | 5.4 | 5.8 | — | 3.8 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.2 | 8.8 | 11.1 | — | 7.7 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 10.2 | 8.5 | 10.8 | — | 7.6 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 25.3 | 17.0 | 28.7 | — | 17.2 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 13.9 | 12.8 | 18.5 | 0.6× | 13.1 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 23.5 | 19.1 | 24.8 | 0.9× | 19.7 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 28.4 | 25.4 | 30.6 | — | 25.1 | 8.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 12.9 | 12.4 | 14.4 | 0.5× | 11.6 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 19.4 | 19.2 | 22.2 | 0.7× | 17.9 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 22.4 | 17.3 | 28.3 | — | 24.7 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 9.5 | 8.5 | 11.5 | 0.4× | 8.8 | 7.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 28.5 | 22.1 | 37.9 | — | 26.2 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 37.7 | 31.9 | 39.7 | — | 31.0 | 12.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 35.8 | 32.8 | 39.3 | — | 32.0 | 12.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 42.8 | 31.2 | 45.0 | — | 38.5 | 12.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 58.8 | 48.6 | 65.4 | — | 53.4 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 29.7 | 22.7 | 31.4 | — | 24.4 | 12.6 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 52.4 | 38.2 | 60.3 | — | 94.0 | 8.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 49.0 | 41.9 | 57.4 | — | 78.4 | 6.8 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 61.9 | 56.1 | 65.6 | — | 95.2 | 13.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 265 | 230 | 272 | — | 250 | 17.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 226 | 206 | 256 | — | 230 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 47.7 | 40.7 | 67.0 | 1.0× | 104 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 9.6 | 8.1 | 11.1 | — | 7.4 | 6.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 8.9 | 8.0 | 9.7 | — | 6.8 | 6.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 12.5 | 10.4 | 14.4 | — | 9.2 | 12.5 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 13.6 | 11.6 | 16.2 | — | 10.5 | 12.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 11.3 | 10.5 | 13.0 | — | 8.8 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 5.3 | 5.0 | 7.5 | — | 4.0 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 9.1 | 8.5 | 11.3 | — | 7.4 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 9.5 | 8.6 | 13.9 | — | 8.3 | 10.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 28.7 | 21.5 | 33.5 | — | 30.7 | 8.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 16.5 | 14.0 | 20.5 | 0.6× | 24.7 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 23.6 | 20.7 | 31.9 | 0.8× | 33.4 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 46.0 | 28.5 | 53.0 | — | 62.1 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 30.8 | 19.8 | 33.1 | 0.7× | 35.4 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 29.3 | 25.5 | 43.3 | 0.6× | 39.1 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 24.5 | 16.8 | 28.4 | — | 26.3 | 8.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.0 | 9.6 | 11.1 | 0.4× | 8.9 | 8.5 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 26.7 | 24.2 | 34.4 | — | 26.4 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 165 | 173 | — | 100% | 42.9 | 38.7 | 44.7 | — | 33.4 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 41.3 | 36.0 | 48.6 | — | 39.8 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 55.0 | 38.4 | 58.9 | — | 55.4 | 13.8 |
| rtk summary | 7 | 127 | 134 | — | 57% | 321 | 274 | 341 | — | 315 | 13.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 36.9 | 24.7 | 49.1 | — | 31.1 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 146 | 154 | — | 100% | 346 | 248 | 410 | — | 343 | 36.8 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 302 | 255 | 325 | — | 302 | 36.5 |
| raw pytest | 4 | 431 | 435 | — | 100% | 303 | 267 | 436 | — | 350 | 36.5 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 148 | 154 | — | 100% | 59.3 | 46.6 | 65.8 | — | 52.7 | 20.6 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 55.1 | 45.2 | 61.6 | — | 61.4 | 20.6 |
| raw cargo test | 2 | 3,036 | 3,038 | — | 100% | 45.9 | 36.5 | 53.2 | — | 46.8 | 20.7 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 773 | 735 | 839 | — | 1,635 | 257.2 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 740 | 645 | 747 | — | 1,498 | 250.2 |
| raw tsc | 5 | 77 | 82 | — | 100% | 779 | 669 | 829 | — | 1,710 | 256.4 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 203 | 187 | 211 | — | 275 | 78.9 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 210 | 197 | 229 | — | 297 | 78.7 |
| raw eslint | 2 | 196 | 198 | — | 100% | 185 | 177 | 201 | — | 272 | 79.2 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 794 | 801 | — | 100% | 2,071 | 1,903 | 2,267 | — | 4,464 | 104.6 |
| rtk vitest ¹ | 5 | 65 | 70 | — | 0% | 2,333 | 2,039 | 2,354 | — | 4,893 | 102.2 |
| raw vitest | 3 | 1,505 | 1,508 | — | 100% | 2,158 | 1,738 | 2,339 | — | 4,473 | 103.4 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 1,009 | 889 | 1,135 | — | 1,847 | 126.3 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,073 | 978 | 1,181 | — | 1,899 | 125.8 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 976 | 915 | 1,027 | — | 1,801 | 126.1 |
| rtk jest | 3 | 1,574 | 1,577 | — | 100% | 859 | 740 | 867 | — | 1,586 | 125.9 |
| raw npm test | 2 | 752 | 754 | — | 100% | 986 | 829 | 998 | — | 1,754 | 126.4 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 154 | 196 | — | 4/4 PNGs | 2,207 | 2,075 | 2,334 | — | 2,252 | 192.1 |
| agent-browser (12 calls) ¹ | 113 | 228 | 341 | — | 4/4 PNGs | 2,641 | 2,489 | 2,942 | — | 2,624 | 191.5 |
| agent-browser batch (1 call) | 119 | 228 | 347 | — | 4/4 PNGs | 3,081 | 2,387 | 3,159 | — | 2,671 | 191.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,666 | 1,150 | 1,708 | — | 2,130 | 190.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,680 | 1,467 | 1,731 | — | 2,382 | 188.7 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,084 | 1,728 | 2,434 | — | 2,867 | 191.8 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 2,349 | 2,019 | 2,499 | — | 2,995 | 191.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 233 | 208 | 263 | — | 21.1 | 9.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,305 | 994 | 1,312 | — | 1,852 | 190.2 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 2,193 | 2,084 | 2,230 | — | 2,756 | 191.7 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 1,887 | 1,865 | 1,979 | — | 2,392 | 190.2 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,293 | 1,036 | 1,877 | — | 2,143 | 190.7 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 2,249 | 1,492 | 2,387 | — | 2,644 | 191.4 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 2,332 | 1,456 | 2,340 | — | 2,619 | 189.8 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,616 | 1,446 | 1,682 | — | 2,212 | 191.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 2,134 | 1,706 | 2,164 | — | 2,618 | 192.9 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 2,122 | 1,684 | 2,128 | — | 2,600 | 192.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 12.6 | 16.4 |
| console | 9.3 | 10.7 |
| screenshot #card | 160 | 201 |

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
