# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.26; commit: 27f2f89; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 17.1 | 12.2 | 19.7 | — | 8.2 | 6.3 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 16.4 | 14.1 | 17.2 | — | 7.0 | 5.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 21.3 | 20.5 | 22.4 | 1.3× | 13.7 | 12.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 29.4 | 25.9 | 38.6 | — | 27.1 | 12.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 24.2 | 20.4 | 24.9 | 1.5× | 22.4 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 15.3 | 13.9 | 16.8 | 0.9× | 7.4 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 9.2 | 8.9 | 9.4 | — | 7.9 | 8.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 9.1 | 9.0 | 9.5 | — | 8.0 | 8.2 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.8 | 7.3 | 8.0 | — | 6.0 | 12.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.9 | 7.6 | 8.0 | — | 6.2 | 12.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 7.1 | 6.8 | 7.3 | — | 5.3 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 4.9 | 4.7 | 5.0 | — | 3.3 | 3.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 8.3 | 7.9 | 8.7 | — | 6.3 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 8.2 | 7.3 | 8.5 | — | 6.2 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 17.5 | 15.7 | 26.8 | — | 12.3 | 8.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 10.3 | 9.7 | 11.1 | 0.6× | 9.0 | 8.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 15.7 | 15.1 | 17.9 | 0.9× | 14.3 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 17.7 | 15.5 | 27.3 | — | 20.7 | 8.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 11.6 | 10.3 | 12.0 | 0.7× | 10.0 | 8.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 16.7 | 16.2 | 17.4 | 0.9× | 15.2 | 11.0 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 15.5 | 12.7 | 23.0 | — | 15.9 | 8.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 7.5 | 7.1 | 7.8 | 0.5× | 6.1 | 8.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 17.8 | 17.3 | 20.6 | — | 16.5 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 156 | 164 | — | 100% | 27.8 | 22.5 | 28.7 | — | 19.6 | 12.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 26.7 | 22.8 | 28.9 | — | 23.2 | 12.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 23.1 | 22.7 | 27.9 | — | 23.6 | 12.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 36.0 | 35.9 | 37.5 | — | 33.9 | 12.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 17.0 | 16.3 | 18.1 | — | 15.2 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 35.5 | 35.3 | 36.1 | — | 65.0 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 44.8 | 42.6 | 45.6 | — | 60.1 | 6.5 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 52.5 | 50.2 | 54.5 | — | 74.3 | 13.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 200 | 198 | 202 | — | 197 | 17.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 173 | 173 | 175 | — | 171 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 41.5 | 31.9 | 43.1 | 0.9× | 62.3 | 5.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 11.5 | 11.3 | 11.6 | — | 10.0 | 8.7 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.3 | 10.9 | 11.5 | — | 10.1 | 8.6 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 7.7 | 7.5 | 7.7 | — | 6.2 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 8.1 | 8.0 | 9.9 | — | 6.6 | 12.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.3 | 7.1 | 9.1 | — | 5.7 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 4.0 | 3.9 | 4.2 | — | 2.8 | 3.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.7 | 6.5 | 6.7 | — | 5.1 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 7.0 | 6.7 | 7.0 | — | 5.3 | 10.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 23.7 | 22.4 | 26.6 | — | 21.3 | 8.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 14.3 | 13.5 | 15.0 | 0.6× | 18.1 | 8.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 19.9 | 19.5 | 20.3 | 0.8× | 23.4 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 26.0 | 22.7 | 26.8 | — | 38.9 | 9.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 15.9 | 15.6 | 18.5 | 0.6× | 20.7 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 21.3 | 20.6 | 23.7 | 0.8× | 25.4 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 16.0 | 15.7 | 21.5 | — | 16.5 | 8.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 7.4 | 7.4 | 7.7 | 0.5× | 6.2 | 8.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 17.9 | 17.5 | 18.0 | — | 16.6 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 167 | 175 | — | 100% | 30.1 | 27.5 | 32.2 | — | 24.7 | 12.7 |
| rtk test | 7 | 127 | 134 | — | 14% | 29.9 | 26.6 | 30.6 | — | 26.8 | 13.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 34.0 | 31.3 | 35.6 | — | 34.9 | 13.9 |
| rtk summary | 7 | 127 | 134 | — | 57% | 247 | 245 | 249 | — | 248 | 13.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 19.1 | 18.5 | 20.8 | — | 17.2 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 147 | 155 | — | 100% | 230 | 226 | 237 | — | 226 | 36.5 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 229 | 225 | 233 | — | 228 | 36.4 |
| raw pytest | 4 | 432 | 436 | — | 100% | 221 | 218 | 223 | — | 219 | 36.1 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 150 | 156 | — | 100% | 40.1 | 36.9 | 43.5 | — | 35.9 | 20.6 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 36.9 | 36.5 | 37.4 | — | 40.5 | 20.7 |
| raw cargo test | 2 | 3,037 | 3,039 | — | 100% | 29.8 | 29.6 | 30.7 | — | 30.9 | 20.6 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 527 | 520 | 531 | — | 1,077 | 248.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 538 | 515 | 545 | — | 1,092 | 244.6 |
| raw tsc | 5 | 77 | 82 | — | 100% | 515 | 501 | 518 | — | 1,068 | 245.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 165 | 152 | 170 | — | 192 | 78.9 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 150 | 147 | 159 | — | 189 | 78.5 |
| raw eslint | 2 | 199 | 201 | — | 100% | 149 | 141 | 158 | — | 187 | 79.1 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 799 | 806 | — | 100% | 1,714 | 1,512 | 1,847 | — | 3,315 | 104.5 |
| rtk vitest ¹ | 5 | 66 | 71 | — | 0% | 1,579 | 1,502 | 1,584 | — | 3,257 | 103.0 |
| raw vitest | 3 | 1,509 | 1,512 | — | 100% | 1,587 | 1,509 | 1,631 | — | 3,263 | 104.0 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 187 | 193 | — | 100% | 683 | 671 | 689 | — | 1,185 | 124.7 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 671 | 665 | 698 | — | 1,199 | 126.2 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 668 | 667 | 687 | — | 1,173 | 126.3 |
| rtk jest | 3 | 1,576 | 1,579 | — | 100% | 561 | 559 | 563 | — | 1,054 | 122.8 |
| raw npm test | 2 | 752 | 754 | — | 100% | 669 | 660 | 728 | — | 1,189 | 123.1 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 155 | 197 | — | 4/4 PNGs | 1,785 | 1,659 | 1,928 | — | 1,498 | 192.2 |
| agent-browser (12 calls) ¹ | 113 | 232 | 345 | — | 4/4 PNGs | 2,358 | 2,281 | 2,379 | — | 1,872 | 191.9 |
| agent-browser batch (1 call) | 119 | 232 | 351 | — | 4/4 PNGs | 2,337 | 1,986 | 2,415 | — | 1,777 | 192.3 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 829 | 800 | 838 | — | 1,236 | 190.0 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,103 | 917 | 1,146 | — | 1,282 | 188.3 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,400 | 1,169 | 1,590 | — | 1,717 | 191.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,394 | 1,377 | 1,479 | — | 1,562 | 190.3 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 174 | 124 | 218 | — | 9.9 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 794 | 751 | 794 | — | 1,018 | 190.5 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 1,373 | 1,346 | 1,495 | — | 1,526 | 189.8 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 1,418 | 1,342 | 1,572 | — | 1,513 | 190.3 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 770 | 735 | 772 | — | 1,110 | 190.3 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,490 | 1,244 | 1,544 | — | 1,532 | 190.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,419 | 1,297 | 1,613 | — | 1,485 | 189.9 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 941 | 834 | 948 | — | 1,268 | 190.4 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,391 | 1,307 | 1,434 | — | 1,558 | 190.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,372 | 1,350 | 1,383 | — | 1,545 | 190.3 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 8.6 | 9.7 |
| console | 6.4 | 7.7 |
| screenshot #card | 169 | 243 |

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
