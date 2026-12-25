# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.36; commit: 869656d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.7 | 3.6 | 3.8 | — | 3.5 | 110.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.4 | 3.3 | 3.5 | — | 3.3 | 110.0 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 11.0 | 9.7 | 11.7 | 3.2× | 9.5 | 110.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 19.5 | 18.8 | 20.0 | — | 13.9 | 110.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 11.4 | 10.1 | 11.9 | 3.3× | 10.0 | 110.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.1 | 5.1 | 5.8 | 1.5× | 5.2 | 110.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.4 | 2.7 | 4.2 | — | 2.7 | 110.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.6 | 2.5 | 2.8 | — | 2.5 | 110.4 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 5.7 | 5.2 | 6.4 | — | 4.7 | 110.4 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 5.9 | 5.0 | 6.4 | — | 4.5 | 110.4 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 5.4 | 4.0 | 5.7 | — | 3.5 | 110.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.8 | 2.0 | — | 1.7 | 110.4 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 4.8 | 4.0 | 5.0 | — | 3.6 | 110.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.0 | 4.3 | 5.0 | — | 3.4 | 110.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 5.0 | 4.6 | 5.2 | — | 4.8 | 110.4 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 4.8 | 4.5 | 4.9 | 1.0× | 4.6 | 110.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 3.2 | 3.1 | 3.3 | 0.6× | 3.0 | 110.4 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 8.3 | 7.9 | 8.8 | 1.7× | 6.9 | 110.4 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 5.8 | 5.1 | 6.4 | — | 7.3 | 110.4 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 3.6 | 3.4 | 3.9 | 0.6× | 3.4 | 110.4 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 8.7 | 8.0 | 9.5 | 1.5× | 7.2 | 110.4 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.4 | 3.0 | 3.7 | — | 3.4 | 110.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.2 | 3.0 | 3.4 | 0.9× | 3.2 | 110.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.5 | 1.4 | 1.6 | 0.4× | 1.3 | 110.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 8.3 | 7.6 | 8.6 | — | 6.7 | 110.4 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 135 | 143 | — | 100% | 12.8 | 12.6 | 12.9 | — | 12.0 | 110.4 |
| rtk test | 7 | 118 | 125 | — | 14% | 17.1 | 16.5 | 17.8 | — | 15.6 | 110.4 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 18.3 | 17.1 | 19.0 | — | 17.8 | 110.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 25.5 | 24.9 | 27.6 | — | 25.0 | 110.4 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 8.7 | 8.5 | 8.8 | — | 8.4 | 110.4 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 13.5 | 13.3 | 14.4 | — | 31.3 | 113.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 11.5 | 11.2 | 12.2 | — | 28.7 | 113.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 28.6 | 26.8 | 29.0 | — | 49.3 | 113.0 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 79.6 | 77.5 | 79.9 | — | 75.7 | 113.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 56.8 | 56.5 | 57.1 | — | 55.7 | 113.0 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 14.1 | 13.4 | 14.5 | 1.2× | 38.6 | 113.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 3.9 | 3.8 | 4.0 | — | 3.7 | 113.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.5 | 3.5 | 3.6 | — | 3.4 | 113.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 6.5 | 5.9 | 6.8 | — | 5.1 | 113.0 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 6.6 | 6.3 | 7.2 | — | 5.6 | 113.0 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 5.4 | 4.8 | 7.3 | — | 3.8 | 113.0 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.8 | 2.0 | — | 1.7 | 113.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.2 | 4.4 | 5.7 | — | 3.7 | 113.0 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.4 | 4.3 | 5.5 | — | 3.6 | 113.0 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 7.1 | 5.9 | 7.6 | — | 11.1 | 114.2 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 6.7 | 5.8 | 7.0 | 0.9× | 10.6 | 114.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 5.4 | 4.4 | 5.8 | 0.8× | 8.9 | 114.2 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 11.7 | 10.5 | 12.6 | 1.6× | 14.0 | 114.2 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 12.2 | 10.7 | 12.3 | — | 21.2 | 114.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 7.9 | 7.4 | 8.5 | 0.6× | 11.9 | 114.2 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 15.2 | 14.5 | 15.6 | 1.3× | 17.7 | 114.2 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.0 | 3.5 | 4.2 | — | 4.5 | 114.2 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.7 | 3.5 | 3.9 | 0.9× | 4.3 | 114.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.0 | 2.0 | 2.1 | 0.5× | 2.1 | 114.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 9.5 | 8.8 | 9.8 | — | 8.9 | 114.2 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 16.4 | 15.3 | 16.5 | — | 15.4 | 114.5 |
| rtk test | 7 | 127 | 134 | — | 14% | 22.0 | 20.3 | 23.8 | — | 21.2 | 114.5 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 29.1 | 28.5 | 30.8 | — | 33.5 | 114.5 |
| rtk summary | 7 | 127 | 134 | — | 57% | 175 | 171 | 183 | — | 176 | 114.5 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 10.3 | 10.1 | 10.3 | — | 10.0 | 114.5 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 126 | 134 | — | 100% | 246 | 241 | 246 | — | 246 | 115.5 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 245 | 241 | 245 | — | 244 | 115.5 |
| raw pytest | 4 | 407 | 411 | — | 100% | 237 | 233 | 238 | — | 236 | 115.5 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 128 | 134 | — | 100% | 22.5 | 21.6 | 22.6 | — | 28.9 | 115.5 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 33.1 | 30.5 | 33.7 | — | 38.9 | 115.5 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 18.7 | 18.5 | 20.5 | — | 26.8 | 115.5 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 81.0 | 77.9 | 81.4 | — | 91.9 | 115.5 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 79.2 | 74.2 | 79.5 | — | 88.5 | 115.5 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 608 | 596 | 636 | — | 1,316 | 246.5 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 627 | 625 | 638 | — | 1,334 | 248.4 |
| raw tsc | 5 | 77 | 82 | — | 100% | 643 | 609 | 673 | — | 1,357 | 250.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 163 | 144 | 164 | — | 206 | 115.5 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 158 | 156 | 163 | — | 205 | 115.5 |
| raw eslint | 2 | 127 | 129 | — | 100% | 149 | 139 | 151 | — | 192 | 115.5 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 731 | 738 | — | 100% | 1,302 | 1,252 | 1,313 | — | 3,694 | 125.9 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,279 | 1,227 | 1,302 | — | 3,640 | 124.2 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,304 | 1,244 | 1,308 | — | 3,711 | 127.9 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 678 | 666 | 700 | — | 1,723 | 136.7 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 663 | 653 | 675 | — | 1,697 | 135.2 |
| rtk test npm test | 5 | 111 | 116 | — | 57% | 668 | 654 | 674 | — | 1,731 | 135.2 |
| rtk jest | 3 | 1,504 | 1,507 | — | 100% | 597 | 584 | 602 | — | 1,603 | 133.8 |
| raw npm test | 2 | 752 | 754 | — | 100% | 675 | 649 | 680 | — | 1,703 | 135.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 616 | 528 | 643 | — | 786 | 221.8 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 750 | 697 | 772 | — | 1,213 | 223.0 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 696 | 643 | 696 | — | 1,126 | 224.0 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 356 | 322 | 360 | — | 616 | 218.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 364 | 355 | 375 | — | 706 | 218.7 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 584 | 552 | 585 | — | 969 | 221.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 537 | 533 | 554 | — | 937 | 221.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 104 | 104 | — | 2.2 | 117.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 340 | 325 | 352 | — | 590 | 218.4 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 544 | 515 | 549 | — | 919 | 222.2 |
| agent-browser batch (1 call) | 34 | 161 | 195 | — | 100% | 534 | 509 | 545 | — | 892 | 221.5 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 350 | 335 | 396 | — | 606 | 219.2 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 549 | 537 | 592 | — | 953 | 221.4 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 547 | 537 | 560 | — | 951 | 223.3 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 381 | 346 | 435 | — | 618 | 220.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 574 | 560 | 578 | — | 973 | 222.8 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 552 | 530 | 557 | — | 947 | 222.5 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.4 | 9.0 |
| console | 2.6 | 9.0 |
| screenshot #card | 32.8 | 49.5 |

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
