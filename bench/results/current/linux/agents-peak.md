# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.32; commit: a22a32a; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 3 runs after 1 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 4/4 runs | 5.2 | 5.2 | 5.5 | — | 5.8 | 9.5 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 4/4 runs | 5.3 | 5.3 | 5.7 | — | 4.9 | 9.5 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 4/4 runs | 16.1 | 14.6 | 16.3 | 3.0× | 15.2 | 10.5 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/4 runs | 30.7 | 30.3 | 31.6 | — | 22.9 | 15.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 4/4 runs | 17.5 | 16.9 | 18.0 | 3.3× | 14.6 | 10.6 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 4/4 runs | 9.1 | 7.4 | 9.3 | 1.7× | 9.0 | 5.4 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 5.2 | 4.9 | 6.9 | — | 4.9 | 9.0 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 5.3 | 4.7 | 7.8 | — | 4.4 | 8.9 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 9.2 | 8.3 | 10.0 | — | 7.7 | 10.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 10.5 | 10.2 | 11.8 | — | 7.9 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 8.1 | 7.3 | 8.3 | — | 6.2 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.6 | 3.5 | 5.0 | — | 3.2 | 7.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 10.2 | 9.1 | 10.6 | — | 6.8 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 7.8 | 6.7 | 10.8 | — | 6.2 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 4/4 runs | 9.1 | 8.4 | 9.2 | — | 8.0 | 7.4 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 4/4 runs | 8.4 | 7.9 | 8.5 | 0.9× | 7.5 | 7.5 |
| git diff --name-only | 5 | 79 | 84 | -8% | 4/4 runs | 6.0 | 5.6 | 6.3 | 0.7× | 5.4 | 5.2 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 4/4 runs | 13.7 | 13.7 | 16.6 | 1.5× | 11.9 | 9.2 |

#### Change counts (8 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 4/4 runs | 9.4 | 8.5 | 9.6 | — | 10.6 | 8.6 |
| git diff --numstat | 5 | 103 | 108 | +6% | 4/4 runs | 6.2 | 6.1 | 7.7 | 0.7× | 6.0 | 5.4 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 4/4 runs | 13.2 | 12.8 | 15.7 | 1.4× | 12.3 | 9.3 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 6.6 | 6.4 | 6.7 | — | 6.0 | 8.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 5.2 | 5.2 | 7.1 | 0.8× | 5.3 | 8.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 3.1 | 3.1 | 3.3 | 0.5× | 2.6 | 5.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 13.0 | 12.9 | 13.0 | — | 11.1 | 10.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | — | 100% | 19.8 | 19.6 | 21.2 | — | 18.4 | 9.5 |
| rtk test | 7 | 118 | 125 | — | 14% | 27.9 | 26.7 | 29.9 | — | 25.3 | 14.6 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 26.7 | 26.3 | 29.3 | — | 27.8 | 11.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 41.6 | 40.9 | 43.1 | — | 39.8 | 14.6 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 14.1 | 14.0 | 14.6 | — | 13.6 | 9.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/4 runs | 24.1 | 22.7 | 24.9 | — | 49.8 | 11.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 4/4 runs | 17.2 | 17.0 | 18.4 | — | 45.4 | 10.3 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/4 runs | 43.3 | 42.9 | 44.1 | — | 79.7 | 15.5 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/4 runs | 114 | 111 | 122 | — | 112 | 21.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/4 runs | 79.9 | 76.7 | 82.7 | — | 77.6 | 15.6 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 4/4 runs | 22.8 | 21.5 | 23.9 | 1.3× | 62.9 | 5.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 7.3 | 7.2 | 7.3 | — | 6.6 | 9.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 6.4 | 6.4 | 7.4 | — | 6.1 | 9.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 11.5 | 11.1 | 12.5 | — | 9.4 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 13.6 | 12.3 | 13.8 | — | 10.5 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 10.0 | 9.7 | 11.3 | — | 7.9 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 4/4 runs | 3.6 | 3.3 | 4.1 | — | 3.0 | 7.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/4 runs | 8.1 | 6.3 | 8.7 | — | 5.4 | 9.6 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/4 runs | 10.6 | 10.6 | 11.2 | — | 6.6 | 9.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 4/4 runs | 12.9 | 12.8 | 13.1 | — | 17.9 | 7.6 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 4/4 runs | 11.9 | 11.4 | 12.2 | 0.9× | 17.4 | 7.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 4/4 runs | 10.2 | 8.8 | 10.4 | 0.8× | 15.4 | 6.0 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 4/4 runs | 20.4 | 19.9 | 20.5 | 1.6× | 23.8 | 9.2 |

#### Change counts (60 files)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 4/4 runs | 21.5 | 20.9 | 24.5 | — | 35.6 | 8.4 |
| git diff --numstat | 5 | 819 | 824 | +18% | 4/4 runs | 14.5 | 13.8 | 18.0 | 0.7× | 20.2 | 6.2 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 4/4 runs | 27.2 | 23.4 | 30.5 | 1.3× | 29.3 | 10.7 |

#### Unified patch (one changed file)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 4/4 runs | 7.7 | 7.1 | 8.0 | — | 7.9 | 8.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 4/4 runs | 7.3 | 6.1 | 8.0 | 0.9× | 7.6 | 8.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 4/4 runs | 4.5 | 4.3 | 5.2 | 0.6× | 4.2 | 6.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/4 runs | 18.6 | 16.8 | 19.6 | — | 15.2 | 10.2 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 28.1 | 26.3 | 28.2 | — | 26.1 | 9.7 |
| rtk test | 7 | 127 | 134 | — | 14% | 36.3 | 34.4 | 40.9 | — | 36.6 | 16.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 47.9 | 47.2 | 48.2 | — | 57.9 | 16.5 |
| rtk summary | 7 | 127 | 134 | — | 57% | 321 | 320 | 321 | — | 319 | 16.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 18.3 | 18.2 | 18.6 | — | 17.6 | 9.3 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 122 | 130 | — | 100% | 456 | 441 | 458 | — | 457 | 31.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 458 | 451 | 462 | — | 462 | 31.7 |
| raw pytest | 4 | 407 | 411 | — | 100% | 450 | 448 | 450 | — | 449 | 31.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 37.3 | 36.2 | 37.4 | — | 51.0 | 17.6 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 49.9 | 48.1 | 50.4 | — | 63.5 | 17.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 33.0 | 32.7 | 33.1 | — | 48.6 | 17.8 |

#### TypeScript: tsc on 40 files, 3 errors

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,094 | 1,090 | 1,119 | — | 2,186 | 245.2 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,091 | 1,080 | 1,092 | — | 2,169 | 247.4 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,088 | 1,065 | 1,129 | — | 2,186 | 244.8 |

#### ESLint on 40 files, 2 errors and 1 warning

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 235 | 224 | 241 | — | 305 | 85.8 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 246 | 239 | 248 | — | 313 | 89.5 |
| raw eslint | 2 | 127 | 129 | — | 100% | 233 | 219 | 245 | — | 299 | 85.4 |

#### Vitest: 30 test files, 3 failing

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 733 | 740 | — | 100% | 2,181 | 2,122 | 2,198 | — | 6,229 | 126.5 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 2,195 | 2,118 | 2,246 | — | 6,299 | 125.0 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 2,163 | 2,109 | 2,247 | — | 6,308 | 127.5 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | — | 100% | 1,222 | 1,194 | 1,228 | — | 3,067 | 135.7 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,227 | 1,210 | 1,230 | — | 3,047 | 133.2 |
| rtk test npm test | 5 | 104 | 109 | — | 57% | 1,239 | 1,170 | 1,241 | — | 3,029 | 134.9 |
| rtk jest | 3 | 1,503 | 1,506 | — | 100% | 1,064 | 1,052 | 1,101 | — | 2,875 | 135.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,221 | 1,169 | 1,233 | — | 3,021 | 133.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 729 | 699 | 809 | — | 1,232 | 221.4 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 998 | 966 | 1,019 | — | 1,857 | 224.9 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 899 | 859 | 904 | — | 1,738 | 224.2 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 532 | 511 | 544 | — | 1,026 | 219.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 577 | 561 | 585 | — | 1,101 | 219.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 742 | 738 | 775 | — | 1,493 | 222.0 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 723 | 692 | 739 | — | 1,426 | 220.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 107 | 106 | 107 | — | 3.8 | 7.1 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 512 | 478 | 515 | — | 978 | 221.4 |
| agent-browser (4 calls) | 32 | 157 | 189 | — | 100% | 757 | 722 | 779 | — | 1,488 | 221.4 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 709 | 663 | 723 | — | 1,383 | 221.3 |

#### Accessibility tree of the whole page

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 524 | 501 | 525 | — | 994 | 220.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 751 | 712 | 758 | — | 1,475 | 221.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 723 | 710 | 729 | — | 1,403 | 221.4 |

#### Accessibility tree of one form

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 554 | 525 | 558 | — | 1,050 | 220.7 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 759 | 742 | 852 | — | 1,507 | 221.9 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 712 | 693 | 737 | — | 1,416 | 221.4 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 6.9 | 14.7 |
| console | 5.5 | 14.6 |
| screenshot #card | 49.6 | 50.5 |

#### Tasks only one side has a command for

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
