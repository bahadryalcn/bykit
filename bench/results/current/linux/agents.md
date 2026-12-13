# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.24; commit: 7d43b0f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.8 | 3.7 | 4.2 | — | 5.0 | 109.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.7 | 3.7 | 4.1 | — | 3.6 | 109.1 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 12.4 | 11.0 | 13.1 | 3.3× | 11.1 | 109.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 23.1 | 20.4 | 24.4 | — | 17.3 | 109.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 13.5 | 11.6 | 14.9 | 3.6× | 11.8 | 109.1 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.6 | 5.2 | 6.1 | 1.5× | 6.1 | 108.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 9.1 | 8.9 | 9.4 | — | 8.9 | 109.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 8.4 | 8.2 | 8.6 | — | 8.3 | 109.2 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 6.9 | 6.0 | 7.3 | — | 5.6 | 109.2 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 6.2 | 5.7 | 7.2 | — | 4.8 | 109.2 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 5.1 | 4.4 | 5.3 | — | 3.5 | 109.2 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.7 | 3.3 | — | 1.7 | 109.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.7 | 4.2 | 6.3 | — | 3.5 | 109.2 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 4.9 | 4.2 | 5.3 | — | 3.6 | 109.2 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 6.5 | 6.1 | 6.7 | — | 5.6 | 109.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 3.8 | 3.6 | 4.6 | 0.6× | 3.8 | 109.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 10.2 | 9.4 | 10.7 | 1.6× | 8.5 | 109.2 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 7.3 | 6.2 | 7.8 | — | 8.2 | 109.2 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 4.2 | 4.1 | 4.6 | 0.6× | 4.1 | 109.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 9.6 | 8.9 | 10.6 | 1.3× | 8.8 | 109.2 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.4 | 4.0 | 4.6 | — | 5.1 | 109.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.7 | 1.6 | 1.7 | 0.4× | 1.5 | 109.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 9.4 | 7.9 | 10.2 | — | 7.5 | 109.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 135 | 143 | — | 100% | 14.8 | 14.7 | 14.9 | — | 14.2 | 109.2 |
| rtk test | 7 | 118 | 125 | — | 14% | 20.4 | 20.0 | 21.7 | — | 19.2 | 109.2 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 21.8 | 20.2 | 23.2 | — | 21.7 | 109.2 |
| rtk summary | 7 | 117 | 124 | — | 57% | 32.9 | 30.9 | 34.6 | — | 31.9 | 109.2 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.0 | 10.6 | 11.3 | — | 10.8 | 109.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 18.8 | 18.6 | 19.8 | — | 43.9 | 111.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 14.7 | 13.9 | 15.2 | — | 39.7 | 111.9 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 35.4 | 33.6 | 36.9 | — | 62.4 | 111.9 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 97.8 | 96.7 | 100 | — | 94.6 | 111.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 72.9 | 69.7 | 74.5 | — | 69.9 | 111.9 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 16.7 | 15.7 | 17.5 | 1.1× | 47.8 | 111.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 11.4 | 11.3 | 11.6 | — | 11.1 | 111.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 10.9 | 10.5 | 11.0 | — | 10.7 | 111.9 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.1 | 6.5 | 8.7 | — | 6.1 | 111.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 7.9 | 7.9 | 8.9 | — | 6.9 | 111.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.4 | 5.0 | 6.5 | — | 4.7 | 111.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.1 | 1.9 | 2.2 | — | 1.8 | 112.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.6 | 5.2 | 6.7 | — | 4.3 | 112.2 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.4 | 4.3 | 6.5 | — | 4.0 | 112.2 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 9.0 | 7.2 | 9.1 | — | 13.0 | 114.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 5.7 | 4.9 | 6.3 | 0.6× | 10.6 | 114.2 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 13.2 | 12.2 | 13.6 | 1.5× | 16.3 | 114.2 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 14.1 | 12.5 | 15.1 | — | 25.3 | 114.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 9.2 | 8.3 | 9.5 | 0.7× | 14.0 | 114.2 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 17.8 | 17.2 | 18.1 | 1.3× | 21.0 | 114.2 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 5.5 | 4.0 | 5.5 | — | 6.7 | 114.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.5 | 2.3 | 2.6 | 0.4× | 2.5 | 114.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 11.0 | 10.2 | 11.7 | — | 10.5 | 114.2 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 20.4 | 20.2 | 20.6 | — | 19.7 | 114.2 |
| rtk test | 7 | 127 | 134 | — | 14% | 29.1 | 26.4 | 29.9 | — | 28.5 | 114.2 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 38.6 | 36.4 | 39.5 | — | 44.5 | 114.2 |
| rtk summary | 7 | 127 | 134 | — | 57% | 239 | 236 | 240 | — | 238 | 114.2 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 13.9 | 13.5 | 14.1 | — | 13.6 | 114.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 124 | 132 | — | 100% | 322 | 320 | 322 | — | 324 | 114.2 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 354 | 329 | 358 | — | 329 | 114.2 |
| raw pytest | 4 | 405 | 409 | — | 100% | 313 | 312 | 314 | — | 313 | 114.2 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 26.3 | 26.2 | 26.4 | — | 35.7 | 114.2 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 81.2 | 38.4 | 82.0 | — | 48.1 | 114.2 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 23.1 | 22.8 | 23.4 | — | 34.3 | 114.2 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 790 | 779 | 791 | — | 1,586 | 247.2 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 821 | 787 | 824 | — | 1,577 | 244.7 |
| raw tsc | 5 | 77 | 82 | — | 100% | 775 | 775 | 784 | — | 1,567 | 245.6 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 175 | 174 | 175 | — | 225 | 114.2 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 178 | 175 | 181 | — | 224 | 114.2 |
| raw eslint | 2 | 121 | 123 | — | 100% | 170 | 170 | 171 | — | 220 | 114.2 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 724 | 731 | — | 100% | 1,555 | 1,532 | 1,578 | — | 4,459 | 128.0 |
| rtk vitest ¹ | 5 | 40 | 45 | — | 0% | 1,548 | 1,534 | 1,554 | — | 4,439 | 123.0 |
| raw vitest | 3 | 1,403 | 1,406 | — | 100% | 1,541 | 1,523 | 1,560 | — | 4,443 | 124.6 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 166 | 172 | — | 100% | 894 | 885 | 899 | — | 2,205 | 134.8 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 904 | 898 | 904 | — | 2,207 | 136.0 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 891 | 877 | 915 | — | 2,190 | 135.4 |
| rtk jest | 3 | 1,500 | 1,503 | — | 100% | 812 | 793 | 820 | — | 2,129 | 132.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 878 | 873 | 897 | — | 2,188 | 135.4 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 131 | 173 | — | 4/4 PNGs | 672 | 603 | 704 | — | 966 | 225.3 |
| agent-browser (12 calls) ¹ | 113 | 136 | 249 | — | 4/4 PNGs | 807 | 771 | 821 | — | 1,401 | 228.1 |
| agent-browser batch (1 call) | 119 | 136 | 255 | — | 4/4 PNGs | 780 | 772 | 781 | — | 1,396 | 227.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 441 | 413 | 443 | — | 781 | 223.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 483 | 436 | 617 | — | 859 | 222.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 656 | 612 | 735 | — | 1,197 | 225.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 621 | 617 | 629 | — | 1,133 | 225.4 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 104 | 104 | — | 2.3 | 115.7 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 458 | 427 | 471 | — | 740 | 223.8 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 637 | 605 | 658 | — | 1,111 | 225.7 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 661 | 584 | 670 | — | 1,047 | 224.8 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 432 | 403 | 442 | — | 782 | 224.0 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 642 | 618 | 643 | — | 1,165 | 226.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 653 | 598 | 660 | — | 1,156 | 225.4 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 448 | 397 | 499 | — | 758 | 224.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 658 | 623 | 672 | — | 1,190 | 227.6 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 654 | 642 | 657 | — | 1,205 | 226.6 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.6 | 10.1 |
| console | 3.1 | 11.5 |
| screenshot #card | 34.8 | 50.2 |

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
