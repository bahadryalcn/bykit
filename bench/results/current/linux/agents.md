# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.23; commit: 24d7070; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 4.9 | 4.2 | 5.8 | — | 5.8 | 109.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 4.3 | 4.2 | 4.6 | — | 4.2 | 109.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 13.5 | 12.7 | 13.6 | 3.2× | 13.3 | 109.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 26.2 | 25.0 | 27.5 | — | 19.8 | 109.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 13.5 | 11.9 | 13.7 | 3.2× | 12.0 | 109.9 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.5 | 6.0 | 7.3 | 1.5× | 7.5 | 109.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 10.7 | 10.2 | 11.2 | — | 10.4 | 110.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 9.9 | 9.6 | 10.4 | — | 9.7 | 110.2 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 8.1 | 6.8 | 8.3 | — | 6.5 | 110.2 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.6 | 6.6 | 7.9 | — | 5.8 | 110.2 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.1 | 5.1 | 8.1 | — | 4.1 | 110.2 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.1 | 2.0 | 2.2 | — | 1.9 | 110.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.3 | 5.6 | 7.4 | — | 4.4 | 110.3 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.6 | 4.9 | 7.6 | — | 4.7 | 110.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 7.2 | 6.4 | 7.3 | — | 6.4 | 110.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 4.3 | 4.3 | 5.2 | 0.6× | 4.2 | 110.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 11.5 | 10.4 | 11.9 | 1.6× | 9.7 | 110.3 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 8.2 | 7.5 | 10.0 | — | 9.4 | 110.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 4.8 | 4.7 | 5.3 | 0.6× | 4.7 | 110.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 11.6 | 11.0 | 12.3 | 1.4× | 9.8 | 110.3 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 5.1 | 4.4 | 7.2 | — | 6.3 | 110.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.1 | 1.9 | 2.1 | 0.4× | 1.8 | 110.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 10.2 | 9.5 | 10.6 | — | 8.8 | 110.3 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 135 | 143 | — | 100% | 17.9 | 16.6 | 19.8 | — | 17.5 | 110.3 |
| rtk test | 7 | 118 | 125 | — | 14% | 25.4 | 23.5 | 29.1 | — | 23.2 | 110.3 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 26.3 | 25.2 | 30.9 | — | 26.4 | 110.3 |
| rtk summary | 7 | 117 | 124 | — | 57% | 43.1 | 37.9 | 45.9 | — | 41.4 | 110.3 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 13.0 | 12.2 | 14.7 | — | 12.7 | 110.3 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 21.6 | 21.4 | 22.5 | — | 50.6 | 113.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 16.8 | 16.1 | 17.0 | — | 45.9 | 113.9 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 40.9 | 39.7 | 43.8 | — | 74.5 | 113.9 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 108 | 106 | 113 | — | 106 | 113.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 74.3 | 73.8 | 75.9 | — | 73.8 | 113.9 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 21.2 | 20.0 | 21.5 | 1.3× | 59.5 | 113.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 14.6 | 13.8 | 15.4 | — | 14.4 | 113.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 13.3 | 13.1 | 13.3 | — | 13.1 | 113.9 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 9.0 | 8.2 | 9.4 | — | 7.4 | 113.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 8.7 | 7.8 | 9.9 | — | 7.3 | 113.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.4 | 5.2 | 7.2 | — | 4.4 | 113.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.2 | 2.1 | 2.4 | — | 1.9 | 114.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.1 | 5.5 | 6.6 | — | 4.4 | 114.3 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.6 | 4.7 | 6.1 | — | 4.2 | 114.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 9.4 | 8.3 | 9.5 | — | 14.7 | 114.4 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 6.8 | 5.9 | 7.5 | 0.7× | 12.1 | 114.4 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 15.0 | 14.0 | 16.2 | 1.6× | 19.2 | 114.4 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 17.4 | 14.6 | 18.6 | — | 29.9 | 114.4 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 10.9 | 10.3 | 12.5 | 0.6× | 16.7 | 114.4 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 20.3 | 18.6 | 21.7 | 1.2× | 24.3 | 114.4 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 5.9 | 5.5 | 6.0 | — | 7.9 | 114.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.9 | 2.8 | 3.1 | 0.5× | 3.0 | 114.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 12.9 | 12.1 | 13.1 | — | 12.3 | 114.4 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 24.3 | 23.3 | 24.4 | — | 23.5 | 114.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 32.6 | 31.2 | 37.2 | — | 33.5 | 114.6 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 43.6 | 40.7 | 45.0 | — | 52.2 | 114.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 313 | 310 | 316 | — | 313 | 114.6 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.9 | 15.3 | 16.0 | — | 15.5 | 114.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 125 | 133 | — | 100% | 433 | 429 | 434 | — | 436 | 115.6 |
| rtk pytest | 3 | 189 | 192 | — | 100% | 435 | 432 | 435 | — | 436 | 115.6 |
| raw pytest | 4 | 406 | 410 | — | 100% | 429 | 427 | 430 | — | 429 | 115.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 129 | 135 | — | 100% | 33.3 | 33.3 | 33.5 | — | 47.0 | 115.6 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 47.0 | 44.2 | 50.4 | — | 62.2 | 115.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 30.4 | 29.1 | 31.0 | — | 46.2 | 115.6 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,031 | 1,020 | 1,036 | — | 2,047 | 245.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,020 | 1,020 | 1,036 | — | 2,041 | 244.9 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,021 | 1,011 | 1,023 | — | 2,044 | 249.3 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 222 | 220 | 223 | — | 282 | 115.7 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 229 | 220 | 236 | — | 290 | 115.7 |
| raw eslint | 2 | 124 | 126 | — | 100% | 217 | 213 | 218 | — | 280 | 115.7 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 729 | 736 | — | 100% | 2,015 | 1,997 | 2,021 | — | 5,816 | 128.1 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 2,002 | 1,987 | 2,006 | — | 5,762 | 122.6 |
| raw vitest | 3 | 1,409 | 1,412 | — | 100% | 2,008 | 1,975 | 2,017 | — | 5,761 | 124.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 168 | 174 | — | 100% | 1,152 | 1,100 | 1,166 | — | 2,821 | 133.0 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,146 | 1,139 | 1,163 | — | 2,799 | 134.9 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 1,132 | 1,100 | 1,161 | — | 2,806 | 134.7 |
| rtk jest | 3 | 1,503 | 1,506 | — | 100% | 1,014 | 981 | 1,036 | — | 2,678 | 133.1 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,088 | 1,075 | 1,150 | — | 2,795 | 135.1 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 680 | 674 | 770 | — | 1,122 | 225.3 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 909 | 887 | 917 | — | 1,689 | 228.1 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 874 | 844 | 880 | — | 1,633 | 228.5 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 504 | 478 | 506 | — | 946 | 224.7 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 550 | 508 | 558 | — | 1,013 | 222.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 711 | 695 | 738 | — | 1,355 | 225.2 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 701 | 671 | 712 | — | 1,357 | 225.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 2.4 | 117.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 484 | 474 | 492 | — | 938 | 224.1 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 697 | 690 | 710 | — | 1,370 | 225.6 |
| agent-browser batch (1 call) | 34 | 155 | 189 | — | 100% | 666 | 659 | 676 | — | 1,289 | 225.5 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 499 | 484 | 501 | — | 964 | 230.7 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 729 | 697 | 736 | — | 1,420 | 233.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 706 | 684 | 717 | — | 1,349 | 232.7 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 510 | 497 | 526 | — | 978 | 230.0 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 725 | 709 | 754 | — | 1,406 | 232.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 707 | 677 | 719 | — | 1,363 | 232.4 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.5 | 12.7 |
| console | 2.8 | 12.6 |
| screenshot #card | 33.1 | 50.6 |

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
