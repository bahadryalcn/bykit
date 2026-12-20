# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: 72bbac9; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.6 | 3.6 | 3.7 | — | 4.2 | 109.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.6 | 3.5 | 3.8 | — | 3.5 | 109.8 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 12.6 | 11.6 | 13.0 | 3.5× | 11.0 | 109.8 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 22.4 | 21.0 | 22.7 | — | 15.8 | 109.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 13.4 | 12.1 | 14.2 | 3.7× | 11.4 | 109.8 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.6 | 5.3 | 6.2 | 1.6× | 5.6 | 109.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.1 | 3.2 | 4.1 | — | 3.4 | 110.0 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.2 | 2.9 | 3.8 | — | 3.0 | 110.0 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.5 | 7.1 | 9.3 | — | 6.1 | 110.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.1 | 6.2 | 8.9 | — | 6.0 | 110.0 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.7 | 5.4 | 7.3 | — | 4.5 | 110.0 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 3.6 | 2.1 | 3.6 | — | 2.1 | 110.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.7 | 5.3 | 7.0 | — | 4.8 | 110.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.7 | 5.5 | 7.3 | — | 4.6 | 110.0 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 6.3 | 5.6 | 6.4 | — | 5.8 | 110.0 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 5.8 | 5.6 | 6.3 | 0.9× | 5.8 | 110.0 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 3.9 | 3.7 | 3.9 | 0.6× | 3.6 | 110.0 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 11.2 | 9.7 | 12.8 | 1.8× | 8.6 | 110.0 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 6.9 | 6.2 | 7.4 | — | 8.6 | 110.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 4.2 | 3.9 | 5.0 | 0.6× | 4.1 | 110.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 12.1 | 10.7 | 12.2 | 1.7× | 9.5 | 110.2 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.0 | 3.1 | 4.1 | — | 3.7 | 110.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.5 | 3.1 | 3.7 | 0.9× | 3.4 | 110.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.7 | 1.5 | 1.8 | 0.4× | 1.5 | 110.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 10.1 | 9.1 | 10.3 | — | 8.7 | 110.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 135 | 143 | — | 100% | 14.0 | 12.7 | 14.1 | — | 13.0 | 110.2 |
| rtk test | 7 | 118 | 125 | — | 14% | 19.8 | 18.7 | 20.1 | — | 17.9 | 110.2 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 19.8 | 19.4 | 19.9 | — | 20.1 | 110.2 |
| rtk summary | 7 | 117 | 124 | — | 57% | 27.4 | 26.8 | 30.2 | — | 27.0 | 110.2 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 9.2 | 9.0 | 9.8 | — | 9.2 | 110.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 16.5 | 15.7 | 16.7 | — | 34.8 | 113.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 12.6 | 12.2 | 13.4 | — | 32.5 | 113.8 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 31.9 | 30.6 | 34.1 | — | 56.4 | 113.8 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 83.8 | 82.6 | 88.6 | — | 85.2 | 113.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 60.7 | 59.4 | 63.2 | — | 65.9 | 113.8 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 15.6 | 14.6 | 16.4 | 1.2× | 41.8 | 113.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.2 | 4.0 | 4.3 | — | 3.9 | 113.8 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.8 | 3.7 | 4.0 | — | 3.6 | 113.8 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 7.2 | 6.6 | 8.1 | — | 5.9 | 113.8 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 7.6 | 7.3 | 8.3 | — | 6.1 | 113.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.3 | 6.1 | 6.4 | — | 4.6 | 113.8 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.8 | 1.7 | 1.9 | — | 1.6 | 114.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.1 | 4.7 | 5.8 | — | 3.9 | 114.2 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.2 | 4.6 | 5.9 | — | 3.8 | 114.2 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 7.3 | 6.5 | 7.5 | — | 11.0 | 114.2 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 6.7 | 5.8 | 7.1 | 0.9× | 10.6 | 114.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 5.1 | 4.7 | 5.7 | 0.7× | 9.0 | 114.2 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 11.6 | 10.6 | 11.9 | 1.6× | 13.9 | 114.2 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 12.2 | 9.9 | 12.7 | — | 21.7 | 114.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 8.1 | 7.5 | 9.0 | 0.7× | 12.2 | 114.2 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 16.1 | 15.5 | 16.5 | 1.3× | 18.6 | 114.2 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.2 | 3.6 | 4.7 | — | 4.8 | 114.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.4 | 3.5 | 4.5 | 1.1× | 4.5 | 114.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.2 | 2.0 | 2.3 | 0.5× | 2.2 | 114.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 10.6 | 9.6 | 13.3 | — | 9.4 | 114.2 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 16.4 | 16.1 | 16.6 | — | 15.5 | 114.2 |
| rtk test | 7 | 127 | 134 | — | 14% | 22.6 | 22.3 | 23.8 | — | 22.5 | 114.2 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 29.7 | 27.6 | 30.2 | — | 34.3 | 114.2 |
| rtk summary | 7 | 127 | 134 | — | 57% | 185 | 171 | 189 | — | 181 | 114.2 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 10.6 | 10.2 | 11.1 | — | 10.4 | 114.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 126 | 134 | — | 100% | 249 | 242 | 252 | — | 249 | 115.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 254 | 246 | 255 | — | 252 | 115.8 |
| raw pytest | 4 | 408 | 412 | — | 100% | 245 | 236 | 249 | — | 243 | 115.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 128 | 134 | — | 100% | 22.7 | 21.5 | 22.8 | — | 29.0 | 115.8 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 33.8 | 32.6 | 34.4 | — | 39.4 | 115.8 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 19.0 | 18.6 | 19.1 | — | 26.3 | 115.8 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 83.7 | 79.0 | 87.9 | — | 95.9 | 115.8 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 82.9 | 70.3 | 83.0 | — | 90.9 | 115.8 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 607 | 591 | 628 | — | 1,301 | 251.1 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 612 | 606 | 613 | — | 1,280 | 248.2 |
| raw tsc | 5 | 77 | 82 | — | 100% | 640 | 592 | 640 | — | 1,354 | 249.8 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 138 | 136 | 138 | — | 181 | 115.8 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 150 | 139 | 152 | — | 184 | 115.8 |
| raw eslint | 2 | 130 | 132 | — | 100% | 135 | 129 | 136 | — | 175 | 115.8 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 736 | 743 | — | 100% | 1,248 | 1,229 | 1,265 | — | 3,590 | 125.2 |
| rtk vitest ¹ | 5 | 43 | 48 | — | 0% | 1,269 | 1,226 | 1,278 | — | 3,581 | 123.8 |
| raw vitest | 3 | 1,415 | 1,418 | — | 100% | 1,245 | 1,211 | 1,247 | — | 3,608 | 127.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 166 | 172 | — | 100% | 728 | 664 | 736 | — | 1,743 | 133.4 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 689 | 668 | 754 | — | 1,744 | 137.5 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 669 | 656 | 697 | — | 1,728 | 133.1 |
| rtk jest | 3 | 1,508 | 1,511 | — | 100% | 623 | 599 | 717 | — | 1,666 | 135.2 |
| raw npm test | 2 | 752 | 754 | — | 100% | 667 | 659 | 680 | — | 1,724 | 137.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 134 | 176 | — | 4/4 PNGs | 613 | 506 | 630 | — | 756 | 221.2 |
| agent-browser (12 calls) ¹ | 113 | 148 | 261 | — | 4/4 PNGs | 723 | 703 | 752 | — | 1,203 | 222.6 |
| agent-browser batch (1 call) | 119 | 148 | 267 | — | 4/4 PNGs | 692 | 670 | 718 | — | 1,164 | 221.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 377 | 343 | 377 | — | 648 | 219.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 405 | 379 | 414 | — | 714 | 219.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 602 | 584 | 651 | — | 1,130 | 223.0 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 557 | 540 | 583 | — | 975 | 221.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 104 | 104 | — | 2.3 | 117.2 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 371 | 359 | 372 | — | 628 | 219.8 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 572 | 552 | 578 | — | 1,006 | 220.5 |
| agent-browser batch (1 call) | 34 | 158 | 192 | — | 100% | 559 | 545 | 562 | — | 961 | 222.0 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 363 | 356 | 372 | — | 648 | 219.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 548 | 523 | 565 | — | 965 | 221.1 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 559 | 538 | 587 | — | 1,002 | 221.5 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 362 | 345 | 372 | — | 651 | 219.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 590 | 578 | 599 | — | 1,067 | 222.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 577 | 552 | 584 | — | 998 | 220.9 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.2 | 8.7 |
| console | 2.4 | 8.7 |
| screenshot #card | 41.4 | 48.4 |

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
