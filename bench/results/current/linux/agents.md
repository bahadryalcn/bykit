# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1018-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.25; commit: 65d469f; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 2.7 | 2.5 | 2.8 | — | 3.4 | 109.1 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.4 | 2.3 | 2.6 | — | 2.3 | 109.1 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 7.7 | 6.9 | 8.1 | 3.2× | 7.2 | 109.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 13.5 | 12.7 | 14.6 | — | 10.5 | 109.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 6.9 | 6.1 | 7.2 | 2.8× | 6.1 | 109.1 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 3.8 | 3.2 | 4.0 | 1.6× | 3.7 | 109.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 7.0 | 6.8 | 7.1 | — | 6.8 | 109.3 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 7.1 | 6.9 | 7.3 | — | 7.2 | 109.3 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 4.0 | 3.8 | 4.3 | — | 3.5 | 109.3 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 3.6 | 3.4 | 4.2 | — | 3.2 | 109.3 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 3.0 | 2.8 | 3.6 | — | 2.3 | 109.3 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.3 | 1.2 | 1.3 | — | 1.0 | 109.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 3.2 | 2.7 | 3.5 | — | 2.5 | 109.3 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 3.4 | 2.7 | 3.8 | — | 2.4 | 109.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 4.7 | 3.6 | 4.7 | — | 3.5 | 109.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.4 | 2.3 | 2.4 | 0.5× | 2.1 | 109.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 5.9 | 5.0 | 6.6 | 1.3× | 5.2 | 109.3 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 4.8 | 4.6 | 5.5 | — | 5.4 | 109.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.6 | 2.5 | 2.6 | 0.5× | 2.4 | 109.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 6.5 | 6.0 | 6.7 | 1.4× | 5.7 | 109.3 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.6 | 2.6 | 3.8 | — | 3.7 | 109.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.2 | 1.2 | 1.3 | 0.3× | 1.0 | 109.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 5.9 | 5.3 | 6.0 | — | 5.1 | 109.3 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 13.1 | 12.1 | 13.2 | — | 11.8 | 109.3 |
| rtk test | 7 | 118 | 125 | — | 14% | 15.0 | 14.5 | 15.4 | — | 13.8 | 109.3 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 14.3 | 13.7 | 14.7 | — | 15.4 | 109.3 |
| rtk summary | 7 | 117 | 124 | — | 57% | 25.3 | 24.0 | 26.4 | — | 25.1 | 109.3 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 8.9 | 8.5 | 9.2 | — | 8.7 | 109.3 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 15.3 | 14.4 | 15.8 | — | 29.1 | 112.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 10.9 | 9.5 | 11.1 | — | 23.5 | 112.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 25.2 | 23.5 | 26.2 | — | 40.3 | 112.1 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 63.0 | 61.5 | 64.7 | — | 60.3 | 112.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 38.6 | 35.9 | 41.1 | — | 37.8 | 112.1 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 12.3 | 11.2 | 12.6 | 1.1× | 29.5 | 112.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 9.4 | 9.0 | 9.5 | — | 9.1 | 112.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 9.3 | 8.9 | 9.3 | — | 9.0 | 112.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 4.6 | 4.2 | 4.8 | — | 3.9 | 112.1 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 5.2 | 4.7 | 5.6 | — | 4.6 | 112.1 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 3.5 | 2.9 | 4.3 | — | 2.7 | 112.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.4 | 1.3 | 1.5 | — | 1.2 | 112.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 3.3 | 2.8 | 3.9 | — | 2.6 | 112.1 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 3.0 | 2.8 | 3.9 | — | 2.5 | 112.1 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 66.1 | 65.9 | 67.1 | — | 69.7 | 114.1 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 64.9 | 64.6 | 65.1 | 1.0× | 68.2 | 114.1 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 78.4 | 70.1 | 81.4 | 1.2× | 79.9 | 114.1 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 69.1 | 67.7 | 69.4 | — | 77.1 | 114.1 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 65.8 | 65.2 | 66.1 | 1.0× | 69.2 | 114.1 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 72.0 | 71.7 | 72.3 | 1.0× | 74.2 | 114.1 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.8 | 3.7 | 4.0 | — | 5.1 | 114.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.8 | 1.7 | 1.9 | 0.5× | 1.8 | 114.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 7.1 | 6.6 | 7.4 | — | 6.5 | 114.1 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 141 | 149 | — | 100% | 17.6 | 16.4 | 17.6 | — | 16.8 | 115.0 |
| rtk test | 7 | 127 | 134 | — | 14% | 21.6 | 20.4 | 22.4 | — | 21.9 | 115.0 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 28.1 | 26.5 | 29.2 | — | 32.2 | 115.0 |
| rtk summary | 7 | 127 | 134 | — | 57% | 219 | 218 | 219 | — | 218 | 115.0 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 11.9 | 11.4 | 11.9 | — | 11.5 | 115.0 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 122 | 130 | — | 100% | 286 | 283 | 286 | — | 286 | 116.0 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 282 | 279 | 283 | — | 283 | 116.0 |
| raw pytest | 4 | 406 | 410 | — | 100% | 278 | 276 | 278 | — | 277 | 116.0 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 125 | 131 | — | 100% | 20.3 | 20.1 | 20.4 | — | 27.0 | 116.0 |
| rtk cargo test | 4 | 211 | 215 | — | 100% | 28.6 | 26.3 | 29.0 | — | 32.1 | 116.0 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 16.8 | 16.8 | 17.0 | — | 23.7 | 116.0 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 675 | 675 | 680 | — | 1,474 | 246.7 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 681 | 678 | 689 | — | 1,480 | 249.9 |
| raw tsc | 5 | 77 | 82 | — | 100% | 682 | 655 | 685 | — | 1,463 | 248.6 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 166 | 160 | 167 | — | 219 | 116.0 |
| rtk lint eslint | 5 | 110 | 115 | — | 100% | 166 | 157 | 167 | — | 217 | 116.0 |
| raw eslint | 2 | 124 | 126 | — | 100% | 160 | 155 | 161 | — | 212 | 116.0 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 726 | 733 | — | 100% | 1,387 | 1,381 | 1,395 | — | 3,964 | 125.4 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 1,385 | 1,378 | 1,395 | — | 3,955 | 123.5 |
| raw vitest | 3 | 1,407 | 1,410 | — | 100% | 1,389 | 1,350 | 1,395 | — | 3,945 | 124.0 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | — | 100% | 830 | 803 | 836 | — | 1,946 | 137.3 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 818 | 811 | 830 | — | 1,938 | 136.9 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 823 | 811 | 827 | — | 1,948 | 137.0 |
| rtk jest | 3 | 1,503 | 1,506 | — | 100% | 745 | 741 | 753 | — | 1,850 | 135.8 |
| raw npm test | 2 | 752 | 754 | — | 100% | 821 | 788 | 826 | — | 1,923 | 138.5 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 507 | 501 | 510 | — | 770 | 225.9 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 716 | 702 | 719 | — | 1,140 | 228.5 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 695 | 681 | 698 | — | 1,106 | 227.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 334 | 317 | 336 | — | 588 | 222.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 364 | 337 | 365 | — | 682 | 222.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 555 | 471 | 556 | — | 900 | 225.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 541 | 489 | 553 | — | 881 | 226.1 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 103 | 104 | — | 1.9 | 117.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 329 | 312 | 334 | — | 582 | 223.8 |
| agent-browser (4 calls) | 32 | 160 | 192 | — | 100% | 533 | 476 | 541 | — | 875 | 225.1 |
| agent-browser batch (1 call) | 34 | 159 | 193 | — | 100% | 524 | 474 | 532 | — | 864 | 224.9 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 331 | 322 | 336 | — | 617 | 223.2 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 551 | 530 | 554 | — | 891 | 226.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 526 | 494 | 539 | — | 871 | 224.8 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 331 | 316 | 332 | — | 598 | 223.1 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 551 | 483 | 564 | — | 909 | 224.6 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 551 | 473 | 553 | — | 865 | 225.4 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 2.4 | 6.2 |
| console | 1.5 | 6.7 |
| screenshot #card | 33.2 | 47.8 |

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
