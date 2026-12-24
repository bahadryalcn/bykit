# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1024-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.35; commit: 39cd9e3; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 4.3 | 4.1 | 4.4 | — | 5.1 | 110.2 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 4.3 | 4.1 | 4.5 | — | 4.1 | 110.2 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 13.5 | 12.9 | 14.2 | 3.1× | 13.3 | 110.2 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 28.0 | 27.0 | 29.6 | — | 20.6 | 110.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 14.7 | 13.4 | 15.4 | 3.4× | 12.7 | 110.2 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 6.8 | 6.6 | 7.5 | 1.6× | 7.7 | 110.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 3.8 | 3.6 | 3.9 | — | 3.5 | 110.5 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 3.4 | 3.3 | 4.5 | — | 3.3 | 110.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 7.3 | 6.4 | 8.2 | — | 5.8 | 110.5 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 8.1 | 6.0 | 8.3 | — | 5.8 | 110.5 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 5.6 | 5.3 | 6.8 | — | 4.3 | 110.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.4 | 2.2 | 2.9 | — | 2.2 | 110.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.6 | 5.1 | 7.1 | — | 4.7 | 110.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.6 | 5.4 | 7.0 | — | 4.3 | 110.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 6.9 | 6.0 | 7.6 | — | 6.5 | 110.5 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 6.1 | 5.9 | 6.1 | 0.9× | 5.9 | 110.5 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 4.3 | 4.3 | 4.3 | 0.6× | 4.0 | 110.5 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 11.6 | 9.9 | 12.4 | 1.7× | 9.8 | 110.5 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 8.1 | 6.8 | 8.7 | — | 9.8 | 110.5 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 5.0 | 4.7 | 5.7 | 0.6× | 4.8 | 110.5 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 11.9 | 11.2 | 12.5 | 1.5× | 10.4 | 110.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.6 | 3.8 | 4.6 | — | 4.2 | 110.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 4.0 | 3.8 | 4.1 | 0.9× | 3.9 | 110.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.0 | 2.0 | 2.1 | 0.4× | 1.7 | 110.5 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 11.2 | 10.6 | 11.8 | — | 9.9 | 110.5 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 17.3 | 17.1 | 18.4 | — | 17.1 | 110.5 |
| rtk test | 7 | 118 | 125 | — | 14% | 24.0 | 22.1 | 25.9 | — | 23.0 | 110.5 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 23.7 | 23.0 | 27.7 | — | 25.4 | 110.5 |
| rtk summary | 7 | 117 | 124 | — | 57% | 38.3 | 37.7 | 44.0 | — | 38.8 | 110.5 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 12.7 | 11.9 | 12.7 | — | 12.2 | 110.5 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 21.4 | 20.6 | 21.6 | — | 46.2 | 114.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 14.6 | 14.5 | 15.7 | — | 40.6 | 114.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 41.3 | 39.5 | 43.6 | — | 77.4 | 114.1 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 112 | 109 | 116 | — | 108 | 114.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 74.3 | 73.1 | 74.4 | — | 73.2 | 114.1 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 21.2 | 19.4 | 21.8 | 1.5× | 60.6 | 114.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 5.9 | 5.5 | 5.9 | — | 5.5 | 114.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 5.3 | 5.1 | 5.7 | — | 5.1 | 114.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 8.4 | 8.1 | 8.6 | — | 7.1 | 114.1 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 9.0 | 8.4 | 9.5 | — | 7.6 | 114.1 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.5 | 5.5 | 7.4 | — | 4.4 | 114.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.3 | 2.2 | 2.3 | — | 1.9 | 114.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 7.0 | 5.9 | 7.5 | — | 4.5 | 114.1 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 5.6 | 5.1 | 6.4 | — | 4.5 | 114.1 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 9.2 | 8.4 | 9.4 | — | 14.5 | 114.2 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 8.4 | 8.2 | 8.7 | 0.9× | 14.0 | 114.2 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 6.8 | 5.9 | 7.0 | 0.7× | 12.0 | 114.2 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 14.6 | 14.0 | 15.7 | 1.6× | 19.1 | 114.2 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 16.9 | 14.6 | 17.6 | — | 31.7 | 114.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 11.7 | 11.0 | 14.2 | 0.7× | 17.3 | 114.2 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 21.3 | 19.2 | 21.9 | 1.3× | 25.8 | 114.2 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 5.5 | 4.9 | 5.9 | — | 6.5 | 114.3 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 5.0 | 4.9 | 5.3 | 0.9× | 6.1 | 114.3 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.9 | 2.9 | 2.9 | 0.5× | 3.0 | 114.3 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 13.3 | 12.5 | 13.3 | — | 12.3 | 114.3 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 25.4 | 25.1 | 25.5 | — | 24.5 | 115.1 |
| rtk test | 7 | 127 | 134 | — | 14% | 32.9 | 30.8 | 37.4 | — | 34.2 | 115.1 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 43.8 | 42.1 | 45.3 | — | 53.4 | 115.1 |
| rtk summary | 7 | 127 | 134 | — | 57% | 316 | 309 | 319 | — | 315 | 115.1 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 15.8 | 15.5 | 16.2 | — | 15.6 | 115.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 125 | 133 | — | 100% | 439 | 436 | 439 | — | 440 | 116.0 |
| rtk pytest | 3 | 189 | 192 | — | 100% | 439 | 433 | 446 | — | 441 | 116.0 |
| raw pytest | 4 | 407 | 411 | — | 100% | 433 | 426 | 435 | — | 433 | 116.0 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 33.4 | 32.3 | 33.5 | — | 47.0 | 116.0 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 46.6 | 46.3 | 47.0 | — | 61.9 | 116.0 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 29.8 | 28.9 | 29.8 | — | 45.2 | 116.0 |

#### TypeScript: tsrs on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 123 | 117 | 125 | — | 143 | 116.0 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 115 | 110 | 117 | — | 135 | 116.0 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 1,031 | 1,026 | 1,036 | — | 2,056 | 247.6 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 1,042 | 1,038 | 1,042 | — | 2,060 | 244.2 |
| raw tsc | 5 | 77 | 82 | — | 100% | 1,027 | 1,011 | 1,038 | — | 2,041 | 245.0 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 235 | 226 | 245 | — | 303 | 116.1 |
| rtk lint eslint | 5 | 111 | 116 | — | 100% | 236 | 230 | 241 | — | 297 | 116.1 |
| raw eslint | 2 | 127 | 129 | — | 100% | 222 | 215 | 251 | — | 294 | 116.1 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 735 | 742 | — | 100% | 2,068 | 2,047 | 2,073 | — | 5,900 | 126.3 |
| rtk vitest ¹ | 5 | 42 | 47 | — | 0% | 2,047 | 2,043 | 2,058 | — | 5,875 | 125.5 |
| raw vitest | 3 | 1,413 | 1,416 | — | 100% | 2,031 | 2,010 | 2,073 | — | 5,882 | 127.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 167 | 173 | — | 100% | 1,186 | 1,170 | 1,200 | — | 2,877 | 134.4 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 1,109 | 1,097 | 1,129 | — | 2,834 | 132.7 |
| rtk test npm test | 5 | 104 | 109 | — | 57% | 1,189 | 1,116 | 1,202 | — | 2,862 | 134.7 |
| rtk jest | 3 | 1,505 | 1,508 | — | 100% | 1,043 | 993 | 1,055 | — | 2,697 | 136.8 |
| raw npm test | 2 | 752 | 754 | — | 100% | 1,148 | 1,096 | 1,175 | — | 2,837 | 134.6 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | — | 4/4 PNGs | 677 | 628 | 749 | — | 1,070 | 221.8 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | — | 4/4 PNGs | 880 | 864 | 918 | — | 1,640 | 223.6 |
| agent-browser batch (1 call) | 119 | 144 | 263 | — | 4/4 PNGs | 837 | 814 | 859 | — | 1,575 | 222.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 486 | 475 | 502 | — | 932 | 219.8 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 524 | 519 | 534 | — | 991 | 219.4 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 700 | 676 | 710 | — | 1,367 | 222.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 681 | 669 | 695 | — | 1,296 | 222.9 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 105 | 105 | 105 | — | 2.5 | 117.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 476 | 463 | 478 | — | 910 | 220.1 |
| agent-browser (4 calls) | 32 | 161 | 193 | — | 100% | 680 | 649 | 685 | — | 1,321 | 221.3 |
| agent-browser batch (1 call) | 34 | 154 | 188 | — | 100% | 676 | 627 | 681 | — | 1,273 | 221.8 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 483 | 478 | 506 | — | 932 | 221.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 692 | 667 | 699 | — | 1,338 | 222.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 688 | 685 | 722 | — | 1,341 | 221.2 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 483 | 479 | 488 | — | 932 | 220.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 733 | 685 | 734 | — | 1,415 | 223.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 685 | 670 | 694 | — | 1,302 | 222.2 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 4.4 | 11.0 |
| console | 2.9 | 12.1 |
| screenshot #card | 33.0 | 50.1 |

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
