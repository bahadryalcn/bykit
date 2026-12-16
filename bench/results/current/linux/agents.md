# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.29; commit: 773de2b; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.7 | 3.5 | 3.7 | — | 4.3 | 110.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.5 | 3.5 | 3.7 | — | 3.4 | 110.0 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 12.8 | 12.6 | 13.1 | 3.6× | 11.7 | 110.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 23.5 | 21.6 | 29.0 | — | 17.6 | 110.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 13.4 | 11.3 | 14.5 | 3.8× | 11.7 | 110.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.1 | 5.2 | 6.4 | 1.7× | 6.1 | 110.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.2 | 3.0 | 3.2 | — | 3.0 | 110.1 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.9 | 2.6 | 3.1 | — | 2.7 | 110.1 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 6.2 | 5.9 | 7.2 | — | 5.1 | 110.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 6.3 | 5.5 | 6.5 | — | 4.7 | 110.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 5.3 | 4.6 | 6.6 | — | 4.0 | 110.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.9 | 1.8 | 2.0 | — | 1.7 | 110.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.4 | 4.3 | 5.4 | — | 3.8 | 110.3 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.0 | 4.7 | 7.8 | — | 3.9 | 110.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 5.6 | 5.2 | 5.9 | — | 5.4 | 110.3 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 5.2 | 5.1 | 5.3 | 0.9× | 5.1 | 110.3 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 3.7 | 3.7 | 3.7 | 0.7× | 3.5 | 110.3 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 10.5 | 9.6 | 178 | 1.9× | 9.1 | 110.3 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 6.9 | 6.0 | 6.9 | — | 8.5 | 110.3 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 4.3 | 4.2 | 4.6 | 0.6× | 4.1 | 110.3 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 11.3 | 10.4 | 17.4 | 1.6× | 10.1 | 110.3 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.8 | 3.2 | 3.9 | — | 3.6 | 110.3 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.4 | 3.2 | 3.6 | 0.9× | 3.4 | 110.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.7 | 1.6 | 1.8 | 0.5× | 1.5 | 110.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 9.2 | 8.9 | 10.7 | — | 8.0 | 110.3 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 14.7 | 14.7 | 15.0 | — | 14.2 | 110.3 |
| rtk test | 7 | 118 | 125 | — | 14% | 20.6 | 19.3 | 22.1 | — | 19.3 | 110.3 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 21.3 | 20.2 | 21.8 | — | 21.5 | 110.3 |
| rtk summary | 7 | 117 | 124 | — | 57% | 33.7 | 30.5 | 37.1 | — | 31.6 | 110.3 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 10.8 | 10.7 | 11.0 | — | 10.6 | 110.3 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 17.7 | 17.1 | 18.0 | — | 39.5 | 113.9 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 13.9 | 12.6 | 14.3 | — | 35.3 | 113.9 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 35.7 | 32.6 | 43.0 | — | 62.7 | 113.9 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 99.5 | 97.8 | 102 | — | 96.0 | 113.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 71.0 | 69.8 | 74.3 | — | 70.6 | 113.9 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 16.9 | 16.2 | 17.5 | 1.2× | 48.9 | 113.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.7 | 4.5 | 4.8 | — | 4.4 | 113.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.3 | 4.1 | 4.5 | — | 4.1 | 113.9 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 7.6 | 7.2 | 7.7 | — | 6.3 | 113.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 8.2 | 7.9 | 8.9 | — | 6.9 | 113.9 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.5 | 5.7 | 6.9 | — | 4.9 | 113.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.0 | 1.7 | 2.1 | — | 1.8 | 114.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.1 | 4.5 | 5.7 | — | 3.9 | 114.1 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.2 | 5.0 | 5.9 | — | 3.9 | 114.1 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 8.7 | 7.1 | 9.0 | — | 13.1 | 114.3 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 7.5 | 6.8 | 8.2 | 0.9× | 11.9 | 114.3 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 5.6 | 5.3 | 6.4 | 0.6× | 10.4 | 114.3 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 13.8 | 12.7 | 14.0 | 1.6× | 16.4 | 114.3 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 14.2 | 11.9 | 14.6 | — | 25.0 | 114.3 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 9.2 | 9.0 | 10.0 | 0.6× | 13.9 | 114.4 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 17.9 | 15.7 | 19.1 | 1.3× | 20.7 | 114.3 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.6 | 4.0 | 4.7 | — | 5.1 | 114.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.1 | 3.9 | 4.2 | 0.9× | 4.8 | 114.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.4 | 2.3 | 2.4 | 0.5× | 2.5 | 114.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 10.8 | 9.9 | 11.5 | — | 9.9 | 114.4 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 20.5 | 20.3 | 20.5 | — | 19.7 | 114.4 |
| rtk test | 7 | 127 | 134 | — | 14% | 28.9 | 25.8 | 165 | — | 27.3 | 114.4 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 38.6 | 36.1 | 39.5 | — | 43.7 | 114.4 |
| rtk summary | 7 | 127 | 134 | — | 57% | 245 | 235 | 356 | — | 240 | 114.4 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 13.9 | 13.6 | 13.9 | — | 13.6 | 114.4 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 124 | 132 | — | 100% | 322 | 319 | 332 | — | 327 | 114.8 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 331 | 328 | 331 | — | 331 | 114.8 |
| raw pytest | 4 | 408 | 412 | — | 100% | 319 | 315 | 319 | — | 318 | 114.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 26.4 | 26.1 | 26.4 | — | 35.9 | 114.8 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 37.8 | 37.3 | 38.0 | — | 48.0 | 114.8 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 23.4 | 22.3 | 24.2 | — | 34.2 | 114.8 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 791 | 775 | 793 | — | 1,585 | 243.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 793 | 782 | 798 | — | 1,585 | 246.5 |
| raw tsc | 5 | 77 | 82 | — | 100% | 774 | 769 | 792 | — | 1,570 | 247.8 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 181 | 176 | 183 | — | 234 | 114.8 |
| rtk lint eslint | 5 | 106 | 111 | — | 100% | 188 | 187 | 190 | — | 240 | 114.8 |
| raw eslint | 2 | 130 | 132 | — | 100% | 178 | 174 | 180 | — | 227 | 114.8 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 734 | 741 | — | 100% | 1,594 | 1,559 | 1,597 | — | 4,527 | 126.0 |
| rtk vitest ¹ | 5 | 43 | 48 | — | 0% | 1,588 | 1,582 | 1,589 | — | 4,548 | 122.3 |
| raw vitest | 3 | 1,415 | 1,418 | — | 100% | 1,582 | 1,567 | 1,584 | — | 4,509 | 122.8 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 164 | 170 | — | 100% | 906 | 891 | 911 | — | 2,207 | 133.5 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 893 | 874 | 929 | — | 2,176 | 133.3 |
| rtk test npm test | 5 | 108 | 113 | — | 57% | 909 | 880 | 1,040 | — | 2,180 | 134.6 |
| rtk jest | 3 | 1,509 | 1,512 | — | 100% | 976 | 794 | 1,016 | — | 2,079 | 136.0 |
| raw npm test | 2 | 752 | 754 | — | 100% | 885 | 879 | 894 | — | 2,171 | 133.6 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 134 | 176 | — | 4/4 PNGs | 704 | 577 | 708 | — | 934 | 225.9 |
| agent-browser (12 calls) ¹ | 113 | 148 | 261 | — | 4/4 PNGs | 818 | 785 | 836 | — | 1,389 | 227.7 |
| agent-browser batch (1 call) | 119 | 148 | 267 | — | 4/4 PNGs | 833 | 733 | 834 | — | 1,352 | 228.2 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 408 | 396 | 440 | — | 750 | 222.6 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 480 | 430 | 484 | — | 821 | 221.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 639 | 618 | 662 | — | 1,170 | 225.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 621 | 588 | 639 | — | 1,118 | 226.1 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 104 | 104 | — | 2.4 | 116.1 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 432 | 399 | 543 | — | 748 | 222.6 |
| agent-browser (4 calls) | 32 | 163 | 195 | — | 100% | 678 | 597 | 821 | — | 1,163 | 225.3 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 626 | 593 | 658 | — | 1,088 | 225.9 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 413 | 400 | 442 | — | 752 | 222.7 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 648 | 596 | 658 | — | 1,175 | 225.9 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 619 | 597 | 634 | — | 1,120 | 224.6 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 432 | 411 | 433 | — | 782 | 222.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 643 | 632 | 651 | — | 1,180 | 225.8 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 631 | 614 | 641 | — | 1,127 | 225.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.7 | 9.0 |
| console | 2.6 | 9.8 |
| screenshot #card | 32.6 | 49.6 |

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
