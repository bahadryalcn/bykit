# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.33; commit: c1bbbcb; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.4 | 3.3 | 3.8 | — | 4.0 | 108.8 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 3.2 | 2.9 | 3.3 | — | 2.9 | 108.8 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 13.2 | 12.3 | 13.3 | 4.1× | 12.5 | 108.8 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 24.1 | 20.4 | 24.9 | — | 16.0 | 108.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 10.1 | 9.1 | 12.0 | 3.1× | 9.0 | 108.8 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.6 | 5.5 | 5.9 | 1.7× | 5.9 | 108.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.5 | 3.4 | 3.8 | — | 3.4 | 109.0 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.1 | 3.0 | 3.4 | — | 2.9 | 109.0 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.2 | 6.6 | 7.6 | — | 5.9 | 109.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 7.5 | 5.8 | 8.9 | — | 5.2 | 109.0 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 5.8 | 5.1 | 6.5 | — | 4.2 | 109.0 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.0 | 1.8 | 2.1 | — | 1.6 | 109.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.9 | 4.5 | 6.2 | — | 4.3 | 109.1 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.3 | 4.2 | 6.8 | — | 3.9 | 109.1 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 6.3 | 4.9 | 6.6 | — | 5.9 | 109.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 5.4 | 4.9 | 5.9 | 0.9× | 5.3 | 109.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 3.8 | 3.5 | 3.8 | 0.6× | 3.4 | 109.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 10.2 | 9.5 | 11.5 | 1.6× | 9.2 | 109.1 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 6.7 | 5.7 | 7.5 | — | 8.3 | 109.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 4.1 | 3.9 | 6.7 | 0.6× | 4.2 | 109.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 10.9 | 9.3 | 12.0 | 1.6× | 9.6 | 109.1 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.4 | 3.2 | 5.0 | — | 3.8 | 109.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.8 | 3.0 | 4.4 | 0.9× | 3.6 | 109.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.7 | 1.5 | 1.9 | 0.4× | 1.4 | 109.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 9.1 | 7.9 | 10.3 | — | 7.9 | 109.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 16.5 | 15.4 | 16.9 | — | 15.9 | 109.1 |
| rtk test | 7 | 118 | 125 | — | 14% | 23.2 | 22.2 | 24.0 | — | 20.9 | 109.1 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 21.4 | 20.3 | 27.9 | — | 24.5 | 109.1 |
| rtk summary | 7 | 117 | 124 | — | 57% | 36.3 | 35.6 | 46.0 | — | 36.9 | 109.1 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.7 | 11.6 | 13.3 | — | 11.9 | 109.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 17.3 | 16.7 | 18.2 | — | 35.3 | 111.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 12.9 | 11.9 | 13.0 | — | 29.8 | 111.8 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 36.1 | 32.5 | 37.2 | — | 57.7 | 111.8 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 85.4 | 80.3 | 87.9 | — | 80.9 | 111.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 48.7 | 47.6 | 48.9 | — | 48.0 | 111.8 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 16.9 | 15.9 | 17.1 | 1.3× | 43.8 | 111.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 4.9 | 4.8 | 5.1 | — | 4.6 | 111.8 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 4.8 | 4.3 | 5.2 | — | 4.5 | 111.8 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 7.9 | 7.0 | 8.1 | — | 6.4 | 111.8 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.5 | 7.8 | 9.9 | — | 7.2 | 111.8 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.1 | 5.1 | 6.8 | — | 4.3 | 111.8 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.0 | 1.9 | 2.1 | — | 1.7 | 112.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 5.8 | 4.9 | 6.5 | — | 4.3 | 112.3 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.2 | 4.6 | 6.4 | — | 4.2 | 112.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 7.0 | 6.3 | 7.3 | — | 11.3 | 114.3 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 7.0 | 6.5 | 7.1 | 1.0× | 11.2 | 114.3 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 5.2 | 4.7 | 5.4 | 0.8× | 9.4 | 114.3 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 12.9 | 12.3 | 13.8 | 1.8× | 15.8 | 114.3 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 12.3 | 11.1 | 12.7 | — | 22.6 | 114.3 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 8.3 | 7.9 | 8.7 | 0.7× | 12.8 | 114.3 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 16.7 | 15.4 | 17.9 | 1.4× | 19.6 | 114.3 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.5 | 3.9 | 5.0 | — | 5.3 | 114.3 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.1 | 3.8 | 4.4 | 0.9× | 4.8 | 114.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.4 | 2.2 | 2.6 | 0.5× | 2.5 | 114.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 12.0 | 10.9 | 12.8 | — | 11.5 | 114.3 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 23.4 | 23.1 | 24.2 | — | 23.4 | 114.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 32.1 | 30.4 | 33.4 | — | 32.2 | 114.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 38.6 | 36.5 | 40.1 | — | 47.1 | 114.8 |
| rtk summary | 7 | 127 | 134 | — | 57% | 275 | 272 | 277 | — | 274 | 114.8 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 16.0 | 14.8 | 16.3 | — | 15.5 | 114.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 389 | 378 | 390 | — | 388 | 115.4 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 392 | 389 | 402 | — | 396 | 115.4 |
| raw pytest | 4 | 406 | 410 | — | 100% | 386 | 378 | 388 | — | 386 | 115.4 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | — | 100% | 27.7 | 27.6 | 27.9 | — | 37.1 | 115.4 |
| rtk cargo test | 4 | 211 | 215 | — | 100% | 40.2 | 39.2 | 40.5 | — | 49.6 | 115.4 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 24.6 | 23.8 | 24.6 | — | 35.2 | 115.4 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 133 | 121 | 133 | — | 152 | 115.4 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 122 | 116 | 123 | — | 141 | 115.4 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 963 | 942 | 968 | — | 2,011 | 248.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 964 | 948 | 974 | — | 2,011 | 248.6 |
| raw tsc | 5 | 77 | 82 | — | 100% | 955 | 946 | 963 | — | 1,995 | 247.8 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 217 | 211 | 224 | — | 295 | 115.4 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 221 | 214 | 232 | — | 287 | 115.4 |
| raw eslint | 2 | 124 | 126 | — | 100% | 212 | 210 | 214 | — | 281 | 115.4 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 728 | 735 | — | 100% | 1,948 | 1,916 | 1,951 | — | 5,594 | 126.0 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 1,939 | 1,910 | 1,954 | — | 5,584 | 124.9 |
| raw vitest | 3 | 1,409 | 1,412 | — | 100% | 1,957 | 1,941 | 1,965 | — | 5,639 | 127.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 165 | 171 | — | 100% | 1,073 | 1,053 | 1,075 | — | 2,748 | 135.4 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,104 | 1,051 | 1,113 | — | 2,698 | 135.6 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 1,051 | 1,037 | 1,113 | — | 2,705 | 134.7 |
| rtk jest | 3 | 1,503 | 1,506 | — | 100% | 964 | 939 | 1,012 | — | 2,608 | 134.5 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,088 | 1,024 | 1,117 | — | 2,712 | 133.4 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 715 | 627 | 725 | — | 1,097 | 222.2 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 861 | 855 | 885 | — | 1,646 | 224.3 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 828 | 800 | 832 | — | 1,554 | 224.0 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 464 | 451 | 467 | — | 902 | 220.7 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 513 | 471 | 516 | — | 987 | 220.0 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 718 | 703 | 727 | — | 1,375 | 224.0 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 672 | 657 | 691 | — | 1,286 | 222.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 104 | 105 | — | 2.3 | 116.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 445 | 433 | 457 | — | 890 | 220.3 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 696 | 666 | 699 | — | 1,297 | 221.4 |
| agent-browser batch (1 call) | 34 | 161 | 195 | — | 100% | 671 | 656 | 676 | — | 1,272 | 221.8 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 462 | 452 | 469 | — | 912 | 220.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 724 | 667 | 736 | — | 1,401 | 222.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 681 | 650 | 681 | — | 1,291 | 221.2 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 454 | 444 | 457 | — | 912 | 220.5 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 700 | 675 | 700 | — | 1,323 | 222.2 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 690 | 664 | 698 | — | 1,347 | 223.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.8 | 11.1 |
| console | 2.9 | 12.6 |
| screenshot #card | 33.0 | 50.4 |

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
