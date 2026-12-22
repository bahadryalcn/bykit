# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1021-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.34; commit: d45fd4d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 2.4 | 2.3 | 2.9 | — | 2.8 | 110.3 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.2 | 2.2 | 2.3 | — | 2.0 | 110.3 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 7.6 | 6.8 | 7.7 | 3.5× | 7.2 | 110.3 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 13.7 | 12.8 | 14.2 | — | 10.0 | 110.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 6.6 | 6.1 | 7.1 | 3.0× | 6.0 | 110.3 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 3.9 | 3.1 | 5.3 | 1.8× | 3.6 | 110.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 2.6 | 2.2 | 2.7 | — | 2.3 | 110.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.3 | 2.1 | 3.0 | — | 2.1 | 110.6 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 4.5 | 3.9 | 5.2 | — | 3.6 | 110.6 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 3.9 | 3.4 | 4.1 | — | 3.0 | 110.6 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 2.8 | 2.5 | 3.5 | — | 2.4 | 110.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.4 | 1.3 | 1.4 | — | 1.1 | 110.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 3.6 | 2.8 | 4.4 | — | 2.6 | 110.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 4.0 | 2.8 | 4.2 | — | 2.4 | 110.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.9 | 3.3 | 5.1 | — | 3.5 | 110.6 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 3.4 | 3.3 | 3.5 | 0.9× | 3.3 | 110.6 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.3 | 2.3 | 2.4 | 0.6× | 2.1 | 110.6 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 5.8 | 5.4 | 6.1 | 1.5× | 5.1 | 110.6 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 5.0 | 3.8 | 5.2 | — | 5.6 | 110.6 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.6 | 2.5 | 2.6 | 0.5× | 2.4 | 110.6 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 6.0 | 5.2 | 6.4 | 1.2× | 5.2 | 110.6 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 2.4 | 2.4 | 3.2 | — | 2.4 | 110.6 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 2.6 | 2.3 | 3.1 | 1.1× | 2.4 | 110.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.3 | 1.1 | 2.4 | 0.6× | 1.1 | 110.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 5.7 | 5.1 | 6.1 | — | 5.2 | 110.6 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 131 | 139 | — | 100% | 12.4 | 12.4 | 12.5 | — | 12.1 | 110.6 |
| rtk test | 7 | 118 | 125 | — | 14% | 15.0 | 14.7 | 15.0 | — | 13.7 | 110.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 14.1 | 13.8 | 15.4 | — | 15.4 | 110.6 |
| rtk summary | 7 | 117 | 124 | — | 57% | 25.9 | 24.9 | 26.2 | — | 25.3 | 110.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 8.7 | 8.4 | 8.9 | — | 8.5 | 110.6 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 14.7 | 14.1 | 15.1 | — | 26.5 | 114.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 10.2 | 9.2 | 10.4 | — | 21.0 | 114.2 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 25.4 | 23.4 | 25.7 | — | 39.7 | 114.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 65.9 | 64.2 | 68.1 | — | 62.9 | 114.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 39.9 | 38.5 | 43.5 | — | 39.9 | 114.2 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 12.3 | 11.0 | 12.9 | 1.2× | 29.7 | 114.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 3.5 | 3.4 | 3.5 | — | 3.3 | 114.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.3 | 3.2 | 3.5 | — | 3.2 | 114.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 4.3 | 3.9 | 4.5 | — | 3.5 | 114.2 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 5.0 | 4.7 | 6.3 | — | 4.5 | 114.2 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 3.7 | 2.9 | 4.4 | — | 2.6 | 114.2 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.3 | 1.3 | 2.6 | — | 1.1 | 114.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 3.4 | 2.9 | 3.9 | — | 2.5 | 114.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 3.0 | 2.8 | 3.5 | — | 2.3 | 114.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 5.1 | 4.2 | 5.3 | — | 6.8 | 114.7 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 4.6 | 4.4 | 4.8 | 0.9× | 6.6 | 114.7 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 3.5 | 3.4 | 3.7 | 0.7× | 5.6 | 114.7 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 7.4 | 6.6 | 7.9 | 1.4× | 8.9 | 114.7 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 7.2 | 6.6 | 8.1 | — | 13.2 | 114.7 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 4.9 | 4.7 | 5.1 | 0.7× | 7.0 | 114.7 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 9.5 | 8.9 | 9.7 | 1.3× | 10.4 | 114.7 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.2 | 3.0 | 3.5 | — | 3.8 | 114.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.1 | 3.1 | 3.2 | 1.0× | 3.6 | 114.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.8 | 1.7 | 1.8 | 0.6× | 1.8 | 114.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 7.6 | 6.8 | 8.6 | — | 7.0 | 114.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 18.5 | 18.3 | 18.7 | — | 17.7 | 115.1 |
| rtk test | 7 | 127 | 134 | — | 14% | 21.5 | 20.8 | 22.4 | — | 21.8 | 115.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 26.9 | 26.3 | 28.4 | — | 32.4 | 115.1 |
| rtk summary | 7 | 127 | 134 | — | 57% | 220 | 217 | 221 | — | 220 | 115.1 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 11.7 | 11.5 | 11.8 | — | 11.4 | 115.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 282 | 281 | 283 | — | 283 | 115.8 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 281 | 280 | 282 | — | 282 | 115.8 |
| raw pytest | 4 | 406 | 410 | — | 100% | 276 | 275 | 279 | — | 277 | 115.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 125 | 131 | — | 100% | 20.3 | 20.2 | 20.4 | — | 26.6 | 115.8 |
| rtk cargo test | 4 | 211 | 215 | — | 100% | 27.9 | 25.2 | 28.0 | — | 31.6 | 115.8 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 17.2 | 16.4 | 17.4 | — | 23.7 | 115.8 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 90.0 | 84.7 | 90.3 | — | 103 | 115.8 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 87.0 | 82.2 | 91.2 | — | 102 | 115.8 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 675 | 671 | 676 | — | 1,477 | 247.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 682 | 675 | 690 | — | 1,478 | 246.4 |
| raw tsc | 5 | 77 | 82 | — | 100% | 676 | 668 | 677 | — | 1,470 | 253.0 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 160 | 157 | 162 | — | 214 | 115.8 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 163 | 156 | 164 | — | 212 | 115.8 |
| raw eslint | 2 | 124 | 126 | — | 100% | 154 | 150 | 156 | — | 205 | 115.8 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 726 | 733 | — | 100% | 1,395 | 1,379 | 1,401 | — | 3,965 | 127.0 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 1,371 | 1,349 | 1,390 | — | 3,936 | 124.9 |
| raw vitest | 3 | 1,407 | 1,410 | — | 100% | 1,388 | 1,359 | 1,414 | — | 3,985 | 126.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | — | 100% | 806 | 732 | 814 | — | 1,906 | 135.6 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 808 | 720 | 811 | — | 1,877 | 137.9 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 814 | 804 | 817 | — | 1,900 | 136.6 |
| rtk jest | 3 | 1,501 | 1,504 | — | 100% | 672 | 654 | 736 | — | 1,805 | 134.7 |
| raw npm test | 2 | 752 | 754 | — | 100% | 797 | 717 | 807 | — | 1,884 | 134.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 568 | 451 | 585 | — | 660 | 221.4 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 696 | 664 | 697 | — | 1,046 | 225.4 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 665 | 646 | 666 | — | 1,026 | 224.8 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 329 | 320 | 334 | — | 568 | 220.8 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 345 | 333 | 345 | — | 625 | 220.0 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 544 | 524 | 562 | — | 882 | 221.9 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 506 | 468 | 507 | — | 795 | 222.3 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 104 | 104 | — | 1.9 | 117.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 303 | 294 | 305 | — | 558 | 219.6 |
| agent-browser (4 calls) | 32 | 154 | 186 | — | 100% | 500 | 452 | 524 | — | 855 | 223.3 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 505 | 468 | 506 | — | 832 | 221.6 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 316 | 311 | 336 | — | 581 | 221.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 521 | 493 | 524 | — | 855 | 222.0 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 523 | 488 | 539 | — | 838 | 222.2 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 326 | 310 | 328 | — | 580 | 221.2 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 522 | 471 | 526 | — | 869 | 221.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 490 | 465 | 502 | — | 847 | 222.5 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 2.2 | 6.5 |
| console | 1.5 | 7.1 |
| screenshot #card | 33.0 | 49.0 |

#### Tasks only one side has a command for

**linux x86_64, GitHub-hosted runner**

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
