# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1021-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.37; commit: 6d697ff; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 2.2 | 2.2 | 2.4 | — | 2.1 | 110.3 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.2 | 2.1 | 2.2 | — | 2.0 | 110.3 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 6.8 | 6.3 | 7.0 | 3.1× | 6.5 | 110.3 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 13.4 | 11.2 | 14.2 | — | 9.6 | 110.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 6.0 | 5.4 | 6.6 | 2.8× | 5.4 | 110.3 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 3.6 | 2.9 | 4.8 | 1.7× | 3.4 | 110.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 2.5 | 2.1 | 3.5 | — | 2.1 | 110.7 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.2 | 2.1 | 2.5 | — | 2.1 | 110.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 4.0 | 3.4 | 4.2 | — | 3.2 | 110.7 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 3.4 | 3.1 | 3.9 | — | 2.9 | 110.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 2.6 | 2.5 | 3.3 | — | 2.2 | 110.7 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.2 | 1.2 | 2.1 | — | 1.0 | 110.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 3.5 | 2.6 | 3.9 | — | 2.3 | 110.7 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 2.7 | 2.4 | 2.8 | — | 2.1 | 110.7 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.9 | 3.4 | 4.4 | — | 3.4 | 110.7 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 3.5 | 3.4 | 3.5 | 0.9× | 3.3 | 110.7 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.3 | 2.3 | 2.3 | 0.6× | 2.1 | 110.7 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 5.5 | 5.1 | 6.3 | 1.4× | 5.1 | 110.7 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 4.5 | 3.7 | 4.7 | — | 5.4 | 110.7 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.5 | 2.5 | 3.8 | 0.6× | 2.3 | 110.7 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 6.7 | 4.9 | 6.9 | 1.5× | 5.6 | 110.7 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 2.4 | 2.3 | 2.9 | — | 2.3 | 110.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 2.5 | 2.3 | 2.8 | 1.1× | 2.5 | 110.7 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.2 | 1.1 | 1.6 | 0.5× | 1.0 | 110.7 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 5.4 | 4.6 | 5.5 | — | 4.6 | 110.7 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 12.0 | 12.0 | 12.0 | — | 11.2 | 110.7 |
| rtk test | 7 | 118 | 125 | — | 14% | 13.5 | 12.8 | 14.2 | — | 12.6 | 110.7 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 12.9 | 12.6 | 13.8 | — | 14.3 | 110.7 |
| rtk summary | 7 | 117 | 124 | — | 57% | 24.5 | 23.9 | 24.7 | — | 24.0 | 110.7 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 8.1 | 8.0 | 8.2 | — | 8.0 | 110.7 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 12.1 | 11.0 | 12.5 | — | 21.3 | 114.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 9.5 | 9.2 | 9.9 | — | 18.5 | 114.3 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 21.4 | 20.7 | 21.8 | — | 34.9 | 114.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 55.2 | 53.8 | 55.6 | — | 52.9 | 114.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 30.0 | 29.5 | 35.5 | — | 30.9 | 114.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 11.3 | 9.9 | 11.5 | 1.2× | 26.0 | 114.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 3.3 | 3.3 | 3.6 | — | 3.2 | 114.5 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.4 | 3.2 | 3.4 | — | 3.1 | 114.5 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 4.3 | 4.0 | 5.1 | — | 3.8 | 114.5 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 4.9 | 4.6 | 5.5 | — | 4.3 | 114.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 3.0 | 2.7 | 3.4 | — | 2.4 | 114.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.3 | 1.2 | 1.3 | — | 1.1 | 114.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 3.0 | 2.7 | 3.4 | — | 2.4 | 114.8 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 3.2 | 2.6 | 3.5 | — | 2.4 | 114.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 4.4 | 4.3 | 4.5 | — | 6.6 | 115.0 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 4.4 | 4.1 | 4.7 | 1.0× | 6.6 | 115.0 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 3.3 | 3.0 | 3.4 | 0.7× | 5.6 | 115.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 7.0 | 6.5 | 7.4 | 1.6× | 8.4 | 115.0 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 6.6 | 6.4 | 6.7 | — | 12.1 | 115.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 4.7 | 4.5 | 4.7 | 0.7× | 6.9 | 115.0 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 8.4 | 7.8 | 8.8 | 1.3× | 9.9 | 115.0 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.2 | 3.0 | 3.4 | — | 3.7 | 115.0 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.0 | 3.0 | 3.0 | 0.9× | 3.5 | 115.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.7 | 1.7 | 1.8 | 0.5× | 1.8 | 115.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 6.5 | 6.3 | 7.4 | — | 6.3 | 115.0 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 17.1 | 17.0 | 17.2 | — | 16.5 | 115.2 |
| rtk test | 7 | 127 | 134 | — | 14% | 18.8 | 18.3 | 20.0 | — | 19.5 | 115.2 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 26.1 | 24.7 | 26.5 | — | 30.9 | 115.2 |
| rtk summary | 7 | 127 | 134 | — | 57% | 215 | 215 | 219 | — | 216 | 115.2 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 10.5 | 10.3 | 10.6 | — | 10.3 | 115.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 125 | 133 | — | 100% | 274 | 272 | 276 | — | 275 | 115.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 271 | 268 | 272 | — | 272 | 115.8 |
| raw pytest | 4 | 407 | 411 | — | 100% | 268 | 266 | 271 | — | 268 | 115.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 19.0 | 18.9 | 19.2 | — | 26.0 | 115.8 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 25.1 | 24.0 | 26.1 | — | 31.0 | 115.8 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 16.3 | 16.1 | 16.5 | — | 23.1 | 115.8 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 79.1 | 75.4 | 81.1 | — | 92.7 | 115.8 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 77.4 | 72.8 | 80.9 | — | 90.0 | 115.8 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 642 | 633 | 647 | — | 1,426 | 247.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 646 | 639 | 646 | — | 1,417 | 245.5 |
| raw tsc | 5 | 77 | 82 | — | 100% | 639 | 637 | 643 | — | 1,412 | 246.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 150 | 146 | 154 | — | 197 | 115.8 |
| rtk lint eslint | 5 | 107 | 112 | — | 100% | 156 | 148 | 156 | — | 203 | 115.8 |
| raw eslint | 2 | 127 | 129 | — | 100% | 143 | 140 | 146 | — | 191 | 115.8 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 730 | 737 | — | 100% | 1,316 | 1,309 | 1,317 | — | 3,757 | 124.5 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 1,312 | 1,305 | 1,317 | — | 3,768 | 122.6 |
| raw vitest | 3 | 1,411 | 1,414 | — | 100% | 1,322 | 1,308 | 1,328 | — | 3,796 | 125.3 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 166 | 172 | — | 100% | 801 | 734 | 806 | — | 1,859 | 133.5 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 719 | 711 | 788 | — | 1,837 | 131.0 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 791 | 703 | 798 | — | 1,850 | 134.8 |
| rtk jest | 3 | 1,504 | 1,507 | — | 100% | 721 | 640 | 722 | — | 1,759 | 133.7 |
| raw npm test | 2 | 752 | 754 | — | 100% | 711 | 700 | 784 | — | 1,844 | 133.3 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 452 | 419 | 517 | — | 628 | 220.8 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 646 | 619 | 681 | — | 1,004 | 225.2 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 631 | 596 | 631 | — | 977 | 224.8 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 299 | 291 | 315 | — | 516 | 220.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 333 | 321 | 340 | — | 581 | 220.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 500 | 460 | 528 | — | 799 | 222.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 472 | 436 | 505 | — | 781 | 220.1 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 103 | 104 | — | 1.6 | 117.2 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 300 | 293 | 310 | — | 519 | 221.2 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 468 | 453 | 468 | — | 784 | 221.1 |
| agent-browser batch (1 call) | 34 | 162 | 196 | — | 100% | 491 | 440 | 522 | — | 802 | 222.4 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 317 | 298 | 319 | — | 550 | 220.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 516 | 473 | 528 | — | 843 | 222.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 512 | 459 | 514 | — | 821 | 222.7 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 317 | 304 | 326 | — | 532 | 221.4 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 494 | 454 | 526 | — | 827 | 221.1 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 490 | 469 | 515 | — | 823 | 222.9 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.3 | 6.9 |
| console | 2.2 | 7.4 |
| screenshot #card | 32.7 | 33.5 |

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
