# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.28; commit: 9d40e5b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 4.7 | 4.6 | 4.8 | — | 5.7 | 110.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 4.8 | 4.4 | 5.0 | — | 4.5 | 110.0 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 14.7 | 13.4 | 15.7 | 3.0× | 14.6 | 110.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 29.1 | 23.1 | 32.1 | — | 22.8 | 110.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 17.8 | 15.6 | 18.7 | 3.7× | 15.7 | 110.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.8 | 6.5 | 7.2 | 1.4× | 7.9 | 110.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 4.8 | 4.0 | 5.5 | — | 4.0 | 110.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 4.0 | 3.7 | 4.2 | — | 3.7 | 110.4 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.5 | 6.5 | 8.8 | — | 6.7 | 110.4 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.5 | 6.9 | 10.1 | — | 7.0 | 110.4 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.9 | 5.8 | 8.3 | — | 4.9 | 110.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.4 | 2.4 | 2.5 | — | 2.1 | 110.4 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.6 | 5.9 | 7.4 | — | 4.9 | 110.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.9 | 4.9 | 7.4 | — | 5.0 | 110.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 8.2 | 7.7 | 8.2 | — | 7.1 | 110.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 5.1 | 4.7 | 5.3 | 0.6× | 4.7 | 110.4 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 12.6 | 12.0 | 13.2 | 1.5× | 11.4 | 110.4 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 9.4 | 7.9 | 9.7 | — | 10.7 | 110.4 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 5.6 | 5.3 | 5.9 | 0.6× | 5.2 | 110.4 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 12.8 | 12.3 | 13.2 | 1.4× | 11.9 | 110.4 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 5.1 | 4.7 | 5.8 | — | 6.9 | 110.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.2 | 2.1 | 2.6 | 0.4× | 2.0 | 110.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 12.0 | 11.6 | 12.4 | — | 10.8 | 110.4 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 19.2 | 19.1 | 19.3 | — | 18.4 | 110.4 |
| rtk test | 7 | 118 | 125 | — | 14% | 25.2 | 24.5 | 25.5 | — | 24.3 | 110.4 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 26.1 | 24.9 | 26.4 | — | 27.4 | 110.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 41.3 | 40.3 | 45.7 | — | 41.9 | 110.4 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 14.0 | 13.8 | 14.3 | — | 13.7 | 110.4 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 22.0 | 21.7 | 22.6 | — | 50.1 | 113.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 16.5 | 15.9 | 17.2 | — | 44.4 | 113.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 43.6 | 42.4 | 45.2 | — | 87.5 | 113.0 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 121 | 119 | 123 | — | 119 | 113.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 87.6 | 86.4 | 88.7 | — | 87.2 | 113.0 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 21.0 | 19.7 | 21.6 | 1.3× | 61.0 | 113.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 6.1 | 5.8 | 6.3 | — | 5.7 | 113.0 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 5.6 | 5.3 | 5.8 | — | 5.2 | 113.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.6 | 8.3 | 9.1 | — | 7.7 | 113.0 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.6 | 8.4 | 10.1 | — | 8.3 | 113.0 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 7.2 | 5.8 | 8.7 | — | 5.5 | 113.0 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.5 | 2.2 | 2.6 | — | 2.2 | 113.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.2 | 5.2 | 7.6 | — | 5.0 | 113.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.3 | 5.3 | 6.6 | — | 5.1 | 113.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 11.2 | 9.5 | 11.6 | — | 16.7 | 114.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 7.6 | 6.7 | 8.2 | 0.7× | 14.2 | 114.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 17.0 | 14.8 | 17.7 | 1.5× | 21.9 | 114.5 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 19.0 | 16.6 | 20.3 | — | 33.2 | 114.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 12.9 | 12.2 | 15.1 | 0.7× | 19.7 | 114.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 22.1 | 19.8 | 23.5 | 1.2× | 27.1 | 114.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 6.3 | 5.7 | 6.3 | — | 8.6 | 114.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 3.2 | 3.1 | 3.5 | 0.5× | 3.3 | 114.5 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 14.2 | 14.1 | 14.4 | — | 13.6 | 114.5 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 26.7 | 25.7 | 27.0 | — | 25.9 | 114.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 36.2 | 33.4 | 37.8 | — | 36.2 | 114.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 47.6 | 42.8 | 48.2 | — | 55.2 | 114.9 |
| rtk summary | 7 | 127 | 134 | — | 57% | 314 | 306 | 314 | — | 312 | 114.9 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 18.1 | 17.2 | 18.8 | — | 17.8 | 114.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 124 | 132 | — | 100% | 427 | 421 | 432 | — | 431 | 115.5 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 430 | 427 | 433 | — | 434 | 115.5 |
| raw pytest | 4 | 407 | 411 | — | 100% | 415 | 414 | 423 | — | 418 | 115.5 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 34.2 | 33.8 | 35.1 | — | 46.3 | 115.5 |
| rtk cargo test | 4 | 212 | 216 | — | 100% | 48.2 | 47.3 | 48.8 | — | 60.9 | 115.5 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 30.1 | 29.2 | 30.2 | — | 44.0 | 115.5 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,016 | 999 | 1,026 | — | 2,062 | 248.3 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,020 | 998 | 1,026 | — | 2,057 | 245.5 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,012 | 999 | 1,015 | — | 2,048 | 248.0 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 232 | 222 | 238 | — | 306 | 115.5 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 239 | 236 | 243 | — | 303 | 115.5 |
| raw eslint | 2 | 127 | 129 | — | 100% | 221 | 214 | 228 | — | 302 | 115.5 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 732 | 739 | — | 100% | 2,053 | 2,039 | 2,054 | — | 5,874 | 127.2 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 2,043 | 2,038 | 2,047 | — | 5,890 | 124.0 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 2,038 | 2,019 | 2,045 | — | 5,884 | 125.9 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 166 | 172 | — | 100% | 1,132 | 1,108 | 1,182 | — | 2,851 | 135.1 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,135 | 1,075 | 1,154 | — | 2,818 | 135.5 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 1,116 | 1,106 | 1,124 | — | 2,846 | 133.2 |
| rtk jest | 3 | 1,506 | 1,509 | — | 100% | 1,084 | 1,007 | 1,086 | — | 2,714 | 133.9 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,106 | 1,078 | 1,131 | — | 2,803 | 134.8 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 773 | 700 | 773 | — | 1,230 | 225.7 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 938 | 912 | 949 | — | 1,777 | 227.8 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 898 | 842 | 904 | — | 1,722 | 227.4 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 513 | 500 | 514 | — | 970 | 229.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 568 | 549 | 581 | — | 1,072 | 228.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 745 | 713 | 770 | — | 1,494 | 233.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 727 | 712 | 740 | — | 1,456 | 233.7 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 2.8 | 117.1 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 518 | 498 | 523 | — | 992 | 230.9 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 725 | 713 | 729 | — | 1,419 | 231.7 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 686 | 656 | 711 | — | 1,350 | 232.2 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 494 | 481 | 507 | — | 978 | 230.1 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 709 | 693 | 739 | — | 1,393 | 232.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 707 | 684 | 712 | — | 1,375 | 232.9 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 525 | 498 | 527 | — | 1,006 | 230.6 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 761 | 740 | 763 | — | 1,502 | 233.0 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 734 | 708 | 784 | — | 1,505 | 232.6 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.4 | 11.9 |
| console | 3.3 | 12.5 |
| screenshot #card | 33.0 | 49.9 |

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
