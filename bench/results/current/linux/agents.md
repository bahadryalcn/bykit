# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.22; commit: c77e3d8; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 4.2 | 4.1 | 4.4 | — | 5.7 | 109.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 4.6 | 4.1 | 4.7 | — | 4.2 | 109.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 14.8 | 13.3 | 16.8 | 3.2× | 14.3 | 109.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 28.1 | 25.6 | 28.9 | — | 21.5 | 109.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 15.6 | 13.9 | 17.4 | 3.4× | 13.8 | 109.9 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.5 | 6.1 | 7.3 | 1.4× | 7.6 | 109.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 11.1 | 10.3 | 11.4 | — | 10.5 | 110.3 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.5 | 10.0 | 10.7 | — | 10.3 | 110.3 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.4 | 7.7 | 8.7 | — | 7.0 | 110.3 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.3 | 7.2 | 8.5 | — | 6.0 | 110.3 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.2 | 5.5 | 6.9 | — | 4.5 | 110.3 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.3 | 2.2 | 2.5 | — | 2.0 | 110.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.7 | 5.7 | 7.1 | — | 5.0 | 110.3 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.7 | 6.0 | 7.6 | — | 5.0 | 110.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 8.1 | 6.4 | 8.5 | — | 6.8 | 110.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 4.4 | 4.2 | 5.8 | 0.5× | 4.4 | 110.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 12.0 | 10.4 | 12.5 | 1.5× | 10.2 | 110.3 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 9.3 | 7.6 | 10.3 | — | 10.5 | 110.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 5.0 | 4.8 | 5.8 | 0.5× | 4.8 | 110.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 12.4 | 10.9 | 13.0 | 1.3× | 10.6 | 110.3 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 6.5 | 4.4 | 6.6 | — | 6.8 | 110.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.0 | 2.0 | 2.1 | 0.3× | 1.7 | 110.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 11.0 | 10.5 | 11.7 | — | 9.6 | 110.3 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 17.9 | 16.7 | 18.0 | — | 16.9 | 110.3 |
| rtk test | 7 | 118 | 125 | — | 14% | 26.7 | 25.3 | 28.6 | — | 24.5 | 110.3 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 26.2 | 24.9 | 27.3 | — | 26.5 | 110.3 |
| rtk summary | 7 | 117 | 124 | — | 57% | 41.8 | 39.1 | 42.4 | — | 39.8 | 110.3 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 12.6 | 12.4 | 13.8 | — | 12.7 | 110.3 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 23.3 | 22.7 | 23.7 | — | 53.6 | 113.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 17.8 | 16.6 | 18.3 | — | 49.3 | 113.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 42.2 | 39.4 | 45.4 | — | 79.5 | 113.0 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 109 | 108 | 112 | — | 107 | 113.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 74.3 | 73.0 | 81.0 | — | 75.4 | 113.0 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 21.7 | 20.8 | 23.1 | 1.2× | 62.2 | 113.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 14.6 | 13.9 | 15.0 | — | 14.0 | 113.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 13.7 | 13.4 | 14.3 | — | 13.4 | 113.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.6 | 8.2 | 9.7 | — | 7.8 | 113.0 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 10.3 | 8.6 | 11.8 | — | 8.2 | 113.0 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 8.0 | 6.4 | 8.2 | — | 5.5 | 113.0 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.4 | 2.3 | 2.5 | — | 2.0 | 113.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 7.0 | 6.2 | 7.5 | — | 5.1 | 113.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 7.2 | 6.0 | 7.8 | — | 5.5 | 113.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 10.3 | 9.8 | 11.0 | — | 16.6 | 114.6 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 8.1 | 7.1 | 8.3 | 0.8× | 14.2 | 114.6 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 16.7 | 15.8 | 17.8 | 1.6× | 21.7 | 114.6 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 19.4 | 16.3 | 19.8 | — | 33.6 | 114.6 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 12.3 | 11.7 | 14.8 | 0.6× | 19.6 | 114.6 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 22.5 | 20.2 | 23.5 | 1.2× | 27.3 | 114.6 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 6.3 | 5.8 | 6.9 | — | 8.8 | 114.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 3.3 | 3.1 | 3.6 | 0.5× | 3.4 | 114.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 14.2 | 13.3 | 14.4 | — | 13.6 | 114.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 25.8 | 24.8 | 26.0 | — | 25.0 | 114.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 36.9 | 32.8 | 39.3 | — | 37.2 | 114.6 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 45.8 | 41.6 | 47.0 | — | 53.8 | 114.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 319 | 314 | 325 | — | 319 | 114.6 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 16.7 | 16.1 | 16.9 | — | 16.2 | 114.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 122 | 130 | — | 100% | 457 | 442 | 468 | — | 465 | 115.1 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 472 | 441 | 474 | — | 468 | 115.1 |
| raw pytest | 4 | 406 | 410 | — | 100% | 459 | 433 | 461 | — | 453 | 115.1 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 128 | 134 | — | 100% | 35.8 | 35.4 | 35.9 | — | 49.7 | 115.2 |
| rtk cargo test | 4 | 229 | 233 | — | 100% | 49.9 | 47.2 | 52.0 | — | 63.4 | 115.2 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 31.4 | 30.9 | 31.7 | — | 47.6 | 115.2 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,082 | 1,051 | 1,124 | — | 2,162 | 246.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,080 | 1,068 | 1,083 | — | 2,140 | 245.5 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,086 | 1,078 | 1,097 | — | 2,158 | 247.1 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 225 | 222 | 226 | — | 290 | 115.2 |
| rtk lint eslint | 5 | 107 | 112 | — | 100% | 238 | 229 | 240 | — | 302 | 115.2 |
| raw eslint | 2 | 124 | 126 | — | 100% | 227 | 217 | 228 | — | 290 | 115.2 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 727 | 734 | — | 100% | 2,040 | 2,018 | 2,067 | — | 5,862 | 126.7 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 2,040 | 2,011 | 2,065 | — | 5,895 | 122.8 |
| raw vitest | 3 | 1,409 | 1,412 | — | 100% | 2,062 | 2,017 | 2,063 | — | 5,899 | 124.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | — | 100% | 1,150 | 1,114 | 1,171 | — | 2,878 | 135.3 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,172 | 1,100 | 1,181 | — | 2,871 | 133.7 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 1,151 | 1,130 | 1,158 | — | 2,846 | 135.1 |
| rtk jest | 3 | 1,499 | 1,502 | — | 100% | 1,055 | 1,008 | 1,069 | — | 2,723 | 132.8 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,139 | 1,103 | 1,162 | — | 2,847 | 135.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 688 | 627 | 765 | — | 1,144 | 225.7 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 895 | 879 | 901 | — | 1,688 | 227.6 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 879 | 847 | 891 | — | 1,661 | 227.5 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 548 | 535 | 550 | — | 952 | 223.3 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 593 | 558 | 594 | — | 1,052 | 222.2 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 729 | 702 | 750 | — | 1,407 | 225.9 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 702 | 686 | 712 | — | 1,357 | 225.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 2.7 | 116.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 491 | 477 | 553 | — | 932 | 223.6 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 702 | 685 | 717 | — | 1,358 | 226.1 |
| agent-browser batch (1 call) | 34 | 161 | 195 | — | 100% | 695 | 679 | 713 | — | 1,337 | 225.4 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 500 | 494 | 524 | — | 962 | 223.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 708 | 689 | 725 | — | 1,376 | 226.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 703 | 671 | 715 | — | 1,335 | 225.2 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 518 | 505 | 520 | — | 974 | 223.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 710 | 706 | 713 | — | 1,404 | 225.7 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 706 | 699 | 737 | — | 1,383 | 225.4 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.7 | 11.8 |
| console | 3.0 | 12.7 |
| screenshot #card | 33.0 | 50.8 |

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
