# bykit vs RTK and agent-browser: speed and tokens

- environment: os: macOS 26.7.3; machine: arm64; logical CPUs: 3; bykit: bykit 0.4.23; commit: 24d7070; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.10; node: v24.23.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: Google Chrome Google Chrome 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 16.8 | 15.4 | 20.7 | — | 14.4 | 6.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 19.3 | 17.3 | 22.7 | — | 9.9 | 5.8 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 30.3 | 27.1 | 36.5 | 1.6× | 20.2 | 11.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 38.1 | 37.4 | 42.2 | — | 35.1 | 12.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 32.6 | 27.4 | 36.3 | 1.7× | 29.2 | 12.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 19.4 | 17.3 | 19.9 | 1.0× | 10.0 | 4.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 11.9 | 11.7 | 13.9 | — | 10.2 | 8.1 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 12.1 | 11.3 | 15.7 | — | 10.6 | 8.1 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 12.4 | 10.6 | 12.7 | — | 8.6 | 12.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 11.7 | 10.9 | 13.1 | — | 8.9 | 12.0 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 10.6 | 10.0 | 13.6 | — | 8.1 | 10.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 6.1 | 6.0 | 6.5 | — | 4.2 | 3.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.6 | 9.9 | 11.1 | — | 7.8 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 10.4 | 9.6 | 11.4 | — | 7.7 | 10.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 18.5 | 16.9 | 20.5 | — | 13.1 | 7.8 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 10.9 | 10.0 | 12.2 | 0.6× | 9.0 | 7.8 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 17.8 | 16.6 | 18.8 | 1.0× | 15.2 | 10.9 |

#### Change counts (8 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 28.7 | 20.6 | 30.9 | — | 30.4 | 8.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 13.4 | 10.3 | 15.8 | 0.5× | 11.1 | 8.0 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 21.7 | 19.3 | 23.7 | 0.8× | 19.5 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 23.8 | 20.0 | 25.0 | — | 28.1 | 7.9 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 12.0 | 9.9 | 15.9 | 0.5× | 10.3 | 7.9 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 33.8 | 26.7 | 36.6 | — | 27.6 | 11.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 31.5 | 28.3 | 38.1 | — | 25.7 | 12.7 |
| rtk test | 7 | 118 | 125 | — | 14% | 33.1 | 30.0 | 34.1 | — | 28.3 | 12.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 32.9 | 31.4 | 35.0 | — | 31.0 | 12.6 |
| rtk summary | 7 | 117 | 124 | — | 57% | 47.1 | 45.7 | 50.8 | — | 43.8 | 12.8 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 23.3 | 21.5 | 25.3 | — | 20.7 | 12.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 66.2 | 46.9 | 69.0 | — | 120 | 8.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 55.7 | 51.5 | 62.6 | — | 100 | 6.5 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 85.4 | 69.5 | 94.5 | — | 141 | 13.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 287 | 256 | 360 | — | 302 | 17.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 243 | 221 | 307 | — | 253 | 13.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 60.0 | 52.9 | 63.5 | 1.1× | 109 | 4.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 14.8 | 14.1 | 15.4 | — | 12.9 | 8.5 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 14.9 | 14.1 | 15.1 | — | 13.1 | 8.5 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 12.0 | 10.9 | 15.7 | — | 10.0 | 12.6 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 12.6 | 11.4 | 19.1 | — | 11.2 | 12.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 11.2 | 10.4 | 19.4 | — | 9.5 | 10.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 6.1 | 5.7 | 6.1 | — | 4.0 | 3.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 10.5 | 10.0 | 10.8 | — | 7.7 | 10.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 10.6 | 9.9 | 11.5 | — | 8.0 | 10.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 35.0 | 29.6 | 37.4 | — | 37.3 | 8.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 25.1 | 19.5 | 26.8 | 0.7× | 33.7 | 8.4 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 28.3 | 27.1 | 29.2 | 0.8× | 38.2 | 10.9 |

#### Change counts (60 files)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 41.1 | 30.4 | 43.5 | — | 60.9 | 8.9 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 24.0 | 23.0 | 24.5 | 0.6× | 34.4 | 8.8 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 32.0 | 31.3 | 33.2 | 0.8× | 43.0 | 10.9 |

#### Unified patch (one changed file)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 23.5 | 17.9 | 27.8 | — | 25.9 | 8.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 11.2 | 10.6 | 11.5 | 0.5× | 9.4 | 8.5 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 27.4 | 26.6 | 27.9 | — | 24.4 | 11.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 164 | 172 | — | 100% | 42.5 | 39.6 | 50.8 | — | 35.4 | 12.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 42.4 | 40.8 | 45.5 | — | 40.5 | 12.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 54.7 | 46.5 | 59.7 | — | 54.4 | 14.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 298 | 282 | 306 | — | 292 | 13.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 28.2 | 26.8 | 29.3 | — | 24.5 | 12.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 144 | 152 | — | 100% | 315 | 303 | 322 | — | 310 | 36.5 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 311 | 297 | 316 | — | 305 | 36.5 |
| raw pytest | 4 | 432 | 436 | — | 100% | 296 | 281 | 298 | — | 293 | 36.1 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 147 | 153 | — | 100% | 68.8 | 57.9 | 74.9 | — | 67.8 | 20.7 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 75.9 | 68.6 | 77.3 | — | 79.7 | 20.6 |
| raw cargo test | 2 | 3,037 | 3,039 | — | 100% | 52.8 | 49.7 | 59.0 | — | 57.3 | 20.7 |

#### TypeScript: tsc on 40 files, 3 errors

**macos arm64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 813 | 761 | 902 | — | 1,859 | 256.7 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 829 | 760 | 883 | — | 1,847 | 263.0 |
| raw tsc | 5 | 77 | 82 | — | 100% | 814 | 753 | 841 | — | 1,840 | 266.1 |

#### ESLint on 40 files, 2 errors and 1 warning

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 206 | 203 | 210 | — | 277 | 78.9 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 201 | 197 | 202 | — | 273 | 78.7 |
| raw eslint | 2 | 199 | 201 | — | 100% | 197 | 190 | 201 | — | 277 | 79.1 |

#### Vitest: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 796 | 803 | — | 100% | 2,290 | 2,141 | 2,488 | — | 4,886 | 104.7 |
| rtk vitest ¹ | 5 | 66 | 71 | — | 0% | 2,339 | 2,134 | 2,390 | — | 4,959 | 102.3 |
| raw vitest | 3 | 1,509 | 1,512 | — | 100% | 2,240 | 2,139 | 2,247 | — | 4,944 | 103.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**macos arm64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 186 | 192 | — | 100% | 1,074 | 963 | 1,125 | — | 1,919 | 126.5 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 993 | 951 | 1,015 | — | 1,868 | 126.0 |
| rtk test npm test | 5 | 104 | 109 | — | 57% | 1,045 | 987 | 1,135 | — | 1,947 | 126.1 |
| rtk jest | 3 | 1,577 | 1,580 | — | 100% | 830 | 800 | 846 | — | 1,715 | 126.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,024 | 934 | 1,155 | — | 1,850 | 126.1 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**macos arm64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `Google Chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 155 | 197 | — | 4/4 PNGs | 2,341 | 2,236 | 2,443 | — | 2,617 | 192.5 |
| agent-browser (12 calls) ¹ | 113 | 232 | 345 | — | 4/4 PNGs | 2,906 | 2,808 | 2,946 | — | 2,998 | 192.1 |
| agent-browser batch (1 call) | 119 | 232 | 351 | — | 4/4 PNGs | 2,920 | 2,652 | 3,005 | — | 2,942 | 192.6 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 1,318 | 1,229 | 1,434 | — | 1,958 | 190.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,649 | 1,582 | 1,689 | — | 2,071 | 188.3 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 2,116 | 2,050 | 2,363 | — | 2,753 | 191.2 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,995 | 1,819 | 2,230 | — | 2,712 | 192.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 239 | 224 | 267 | — | 18.7 | 7.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 1,294 | 1,182 | 1,327 | — | 1,920 | 191.0 |
| agent-browser (4 calls) | 32 | 161 | 193 | — | 100% | 2,003 | 1,824 | 2,243 | — | 2,540 | 190.8 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 2,144 | 1,921 | 2,224 | — | 2,625 | 190.3 |

#### Accessibility tree of the whole page

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 1,355 | 1,232 | 1,418 | — | 1,885 | 190.9 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 2,017 | 1,877 | 2,043 | — | 2,422 | 192.4 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 2,021 | 1,910 | 2,066 | — | 2,522 | 190.5 |

#### Accessibility tree of one form

**macos arm64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 1,430 | 1,089 | 1,490 | — | 1,958 | 190.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,944 | 1,744 | 2,004 | — | 2,420 | 190.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,910 | 1,808 | 1,955 | — | 2,307 | 190.3 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**macos arm64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 13.7 | 13.6 |
| console | 11.0 | 14.6 |
| screenshot #card | 161 | 212 |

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
