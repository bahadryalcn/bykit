# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.26; commit: 27f2f89; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.6 | 3.3 | 3.8 | — | 4.6 | 109.9 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.1 | 3.0 | 3.9 | — | 3.1 | 109.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 12.0 | 11.7 | 13.7 | 3.8× | 11.2 | 109.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 28.3 | 24.7 | 29.4 | — | 17.4 | 109.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 11.6 | 10.0 | 12.9 | 3.7× | 8.9 | 109.9 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.9 | 5.2 | 6.5 | 1.9× | 5.8 | 109.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 9.6 | 9.3 | 10.1 | — | 9.5 | 110.3 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 9.3 | 9.2 | 9.4 | — | 9.0 | 110.3 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.7 | 6.6 | 8.3 | — | 5.7 | 110.3 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.4 | 7.8 | 9.6 | — | 5.5 | 110.3 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 6.0 | 5.5 | 6.1 | — | 3.7 | 110.3 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.8 | 1.7 | 1.9 | — | 1.5 | 110.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.4 | 5.3 | 8.5 | — | 4.2 | 110.3 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 7.0 | 4.9 | 7.4 | — | 3.9 | 110.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 5.8 | 5.1 | 6.9 | — | 5.1 | 110.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 3.3 | 3.1 | 5.1 | 0.6× | 3.1 | 110.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 10.4 | 9.0 | 11.1 | 1.8× | 8.3 | 110.3 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 6.9 | 5.1 | 8.3 | — | 7.6 | 110.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 3.5 | 3.4 | 4.1 | 0.5× | 3.4 | 110.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 10.0 | 9.2 | 10.1 | 1.4× | 8.1 | 110.3 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.5 | 4.3 | 5.5 | — | 5.1 | 110.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.6 | 1.5 | 2.0 | 0.4× | 1.4 | 110.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 9.6 | 8.5 | 10.0 | — | 7.4 | 110.3 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 16.2 | 16.1 | 16.2 | — | 15.3 | 110.3 |
| rtk test | 7 | 118 | 125 | — | 14% | 22.9 | 21.9 | 23.7 | — | 19.8 | 110.3 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 22.3 | 21.5 | 23.2 | — | 22.0 | 110.3 |
| rtk summary | 7 | 117 | 124 | — | 57% | 35.8 | 34.6 | 37.2 | — | 33.8 | 110.3 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.8 | 11.6 | 11.9 | — | 11.6 | 110.3 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 18.4 | 18.0 | 19.3 | — | 39.4 | 113.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 13.8 | 12.6 | 14.0 | — | 34.4 | 113.9 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 35.9 | 33.6 | 37.5 | — | 57.9 | 113.9 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 88.0 | 85.8 | 90.8 | — | 80.8 | 113.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 53.9 | 50.0 | 59.0 | — | 52.0 | 113.9 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 15.5 | 14.7 | 16.1 | 1.1× | 41.5 | 113.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 11.9 | 11.8 | 12.5 | — | 11.8 | 113.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.6 | 11.3 | 11.8 | — | 11.3 | 113.9 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.6 | 7.7 | 8.8 | — | 6.3 | 113.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.9 | 8.1 | 10.2 | — | 6.7 | 113.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.2 | 5.2 | 7.7 | — | 3.7 | 113.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.8 | 1.8 | 1.9 | — | 1.6 | 113.9 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.1 | 5.2 | 6.2 | — | 3.7 | 113.9 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.4 | 4.6 | 6.7 | — | 3.7 | 113.9 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 7.4 | 6.9 | 7.5 | — | 10.3 | 114.0 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 5.0 | 4.6 | 5.6 | 0.7× | 8.3 | 114.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 13.9 | 12.8 | 14.5 | 1.9× | 14.7 | 114.0 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 10.9 | 10.4 | 11.2 | — | 20.2 | 114.0 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 7.8 | 7.2 | 7.9 | 0.7× | 11.1 | 114.0 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 16.1 | 14.6 | 16.7 | 1.5× | 17.3 | 114.0 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.4 | 4.1 | 5.5 | — | 6.5 | 114.0 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.4 | 2.2 | 2.5 | 0.5× | 2.4 | 114.0 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 11.9 | 11.6 | 12.0 | — | 10.3 | 114.0 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 145 | 153 | — | 100% | 22.2 | 22.0 | 22.5 | — | 21.5 | 114.0 |
| rtk test | 7 | 127 | 134 | — | 14% | 33.3 | 30.0 | 35.3 | — | 31.4 | 114.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 40.7 | 37.1 | 41.0 | — | 47.2 | 114.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 282 | 279 | 283 | — | 281 | 114.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.0 | 14.6 | 15.1 | — | 14.6 | 114.0 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 125 | 133 | — | 100% | 366 | 358 | 367 | — | 366 | 114.7 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 372 | 366 | 378 | — | 372 | 114.7 |
| raw pytest | 4 | 404 | 408 | — | 100% | 360 | 358 | 364 | — | 361 | 114.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 128 | 134 | — | 100% | 28.8 | 27.6 | 29.0 | — | 37.0 | 114.7 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 40.6 | 38.3 | 42.6 | — | 47.7 | 114.7 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 24.9 | 23.2 | 25.3 | — | 34.1 | 114.7 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 902 | 894 | 907 | — | 1,962 | 250.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 907 | 897 | 911 | — | 1,949 | 249.6 |
| raw tsc | 5 | 77 | 82 | — | 100% | 901 | 888 | 903 | — | 1,954 | 247.1 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 208 | 206 | 210 | — | 275 | 114.7 |
| rtk lint eslint | 5 | 112 | 117 | — | 100% | 216 | 214 | 221 | — | 277 | 114.7 |
| raw eslint | 2 | 118 | 120 | — | 100% | 202 | 197 | 207 | — | 268 | 114.7 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 722 | 729 | — | 100% | 1,829 | 1,820 | 1,836 | — | 5,297 | 124.9 |
| rtk vitest ¹ | 5 | 39 | 44 | — | 0% | 1,845 | 1,832 | 1,861 | — | 5,302 | 122.9 |
| raw vitest | 3 | 1,401 | 1,404 | — | 100% | 1,846 | 1,824 | 1,850 | — | 5,337 | 124.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 1,002 | 990 | 1,018 | — | 2,569 | 135.6 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 996 | 969 | 1,002 | — | 2,569 | 133.2 |
| rtk test npm test | 5 | 107 | 112 | — | 57% | 1,008 | 995 | 1,009 | — | 2,560 | 135.7 |
| rtk jest | 3 | 1,497 | 1,500 | — | 100% | 885 | 877 | 906 | — | 2,415 | 133.1 |
| raw npm test | 2 | 752 | 754 | — | 100% | 983 | 973 | 999 | — | 2,537 | 135.2 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 130 | 172 | — | 4/4 PNGs | 646 | 618 | 729 | — | 1,066 | 225.0 |
| agent-browser (12 calls) ¹ | 113 | 132 | 245 | — | 4/4 PNGs | 878 | 853 | 903 | — | 1,608 | 228.4 |
| agent-browser batch (1 call) | 119 | 132 | 251 | — | 4/4 PNGs | 815 | 807 | 831 | — | 1,528 | 228.1 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 473 | 451 | 496 | — | 892 | 223.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 531 | 489 | 544 | — | 948 | 222.7 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 709 | 691 | 713 | — | 1,344 | 226.0 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 676 | 655 | 680 | — | 1,262 | 225.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 104 | 104 | — | 2.2 | 116.0 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 452 | 445 | 460 | — | 872 | 224.3 |
| agent-browser (4 calls) | 32 | 159 | 191 | — | 100% | 686 | 672 | 689 | — | 1,284 | 226.0 |
| agent-browser batch (1 call) | 34 | 153 | 187 | — | 100% | 658 | 641 | 672 | — | 1,239 | 224.7 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 469 | 461 | 476 | — | 902 | 223.8 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 697 | 652 | 704 | — | 1,331 | 225.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 664 | 653 | 689 | — | 1,268 | 225.2 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 478 | 470 | 483 | — | 898 | 223.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 739 | 674 | 745 | — | 1,349 | 226.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 670 | 641 | 682 | — | 1,289 | 226.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.6 | 10.0 |
| console | 2.4 | 9.7 |
| screenshot #card | 32.8 | 50.2 |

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
