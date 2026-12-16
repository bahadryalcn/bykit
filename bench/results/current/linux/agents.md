# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1021-aws; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.30; commit: 11015bf; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.24.0; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 159.0.8154.58
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 2.2 | 2.2 | 2.3 | — | 2.6 | 110.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 2.1 | 2.1 | 2.2 | — | 1.9 | 110.0 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 7.0 | 6.4 | 7.8 | 3.4× | 6.7 | 110.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 12.7 | 10.9 | 13.1 | — | 9.4 | 110.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 6.3 | 5.3 | 6.6 | 3.0× | 5.7 | 110.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 4.2 | 3.7 | 4.5 | 2.0× | 3.4 | 110.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 2.5 | 2.1 | 2.9 | — | 2.1 | 110.2 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 2.1 | 2.1 | 2.3 | — | 2.0 | 110.2 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 4.1 | 3.4 | 4.2 | — | 3.3 | 110.2 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 3.4 | 3.2 | 4.5 | — | 2.9 | 110.2 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 3.2 | 2.5 | 4.1 | — | 2.2 | 110.2 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.2 | 1.2 | 1.7 | — | 1.0 | 110.4 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 2.7 | 2.6 | 3.5 | — | 2.4 | 110.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 3.0 | 2.6 | 3.7 | — | 2.3 | 110.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 3.8 | 3.4 | 4.7 | — | 3.4 | 110.4 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 3.5 | 3.4 | 3.7 | 0.9× | 3.3 | 110.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 2.3 | 2.3 | 2.3 | 0.6× | 2.1 | 110.4 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 5.5 | 4.7 | 5.7 | 1.5× | 4.9 | 110.4 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 4.8 | 3.7 | 4.9 | — | 5.5 | 110.4 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 2.5 | 2.5 | 2.8 | 0.5× | 2.4 | 110.4 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 5.7 | 5.1 | 6.3 | 1.2× | 5.3 | 110.4 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 2.4 | 2.3 | 2.4 | — | 2.3 | 110.4 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 2.4 | 2.3 | 2.8 | 1.0× | 2.4 | 110.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.2 | 1.1 | 1.3 | 0.5× | 1.0 | 110.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 5.4 | 4.8 | 5.7 | — | 4.7 | 110.4 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | — | 100% | 11.6 | 11.6 | 11.7 | — | 10.8 | 110.4 |
| rtk test | 7 | 118 | 125 | — | 14% | 13.8 | 13.3 | 14.4 | — | 13.1 | 110.4 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 13.5 | 12.6 | 14.0 | — | 14.3 | 110.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 24.4 | 23.6 | 26.0 | — | 24.4 | 110.4 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 8.2 | 8.0 | 8.3 | — | 8.0 | 110.4 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 13.5 | 12.6 | 13.7 | — | 23.4 | 113.1 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 9.3 | 8.2 | 9.5 | — | 18.5 | 113.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 21.7 | 20.4 | 22.5 | — | 35.0 | 113.1 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 55.9 | 55.3 | 56.6 | — | 53.9 | 113.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 30.9 | 30.1 | 33.6 | — | 31.2 | 113.1 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 11.5 | 10.1 | 12.1 | 1.2× | 26.0 | 113.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 3.7 | 3.5 | 3.9 | — | 3.4 | 113.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 3.2 | 3.2 | 3.3 | — | 3.0 | 113.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 4.2 | 3.8 | 4.9 | — | 3.9 | 113.1 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 5.2 | 4.4 | 6.7 | — | 4.5 | 113.1 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 3.0 | 2.7 | 4.1 | — | 2.3 | 113.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 1.3 | 1.2 | 1.3 | — | 1.1 | 113.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 2.8 | 2.7 | 4.0 | — | 2.4 | 113.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 3.6 | 3.2 | 3.9 | — | 2.7 | 113.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 5.0 | 4.4 | 5.8 | — | 6.5 | 114.5 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 4.2 | 4.2 | 4.8 | 0.8× | 6.6 | 114.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 3.2 | 3.0 | 3.4 | 0.6× | 5.4 | 114.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 7.1 | 6.6 | 7.5 | 1.4× | 8.0 | 114.5 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 7.5 | 6.3 | 7.6 | — | 12.6 | 114.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 4.8 | 4.7 | 5.5 | 0.6× | 6.9 | 114.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 8.2 | 7.7 | 8.9 | 1.1× | 9.8 | 114.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 3.7 | 2.9 | 4.1 | — | 3.7 | 114.5 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 3.0 | 2.9 | 3.2 | 0.8× | 3.5 | 114.5 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.8 | 1.7 | 1.8 | 0.5× | 1.8 | 114.5 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 6.6 | 6.2 | 7.1 | — | 6.3 | 114.5 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | — | 100% | 16.3 | 16.1 | 17.5 | — | 16.0 | 114.7 |
| rtk test | 7 | 127 | 134 | — | 14% | 20.7 | 20.1 | 22.1 | — | 21.4 | 114.7 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 26.5 | 25.1 | 28.6 | — | 31.8 | 114.7 |
| rtk summary | 7 | 127 | 134 | — | 57% | 216 | 214 | 218 | — | 216 | 114.7 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 10.8 | 10.4 | 11.4 | — | 10.7 | 114.7 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | — | 100% | 273 | 270 | 274 | — | 274 | 116.0 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 274 | 272 | 277 | — | 275 | 116.0 |
| raw pytest | 4 | 406 | 410 | — | 100% | 271 | 270 | 272 | — | 271 | 116.0 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 18.8 | 18.8 | 18.9 | — | 25.3 | 116.0 |
| rtk cargo test | 4 | 213 | 217 | — | 100% | 24.8 | 23.2 | 25.7 | — | 30.6 | 116.0 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 15.9 | 15.5 | 16.3 | — | 22.4 | 116.0 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 639 | 636 | 643 | — | 1,420 | 245.0 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 636 | 632 | 637 | — | 1,408 | 248.3 |
| raw tsc | 5 | 77 | 82 | — | 100% | 638 | 625 | 652 | — | 1,414 | 247.4 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 152 | 144 | 154 | — | 200 | 116.0 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 157 | 152 | 160 | — | 208 | 116.0 |
| raw eslint | 2 | 124 | 126 | — | 100% | 150 | 146 | 155 | — | 200 | 116.0 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 724 | 731 | — | 100% | 1,338 | 1,328 | 1,343 | — | 3,807 | 125.0 |
| rtk vitest ¹ | 5 | 41 | 46 | — | 0% | 1,324 | 1,308 | 1,327 | — | 3,773 | 124.8 |
| raw vitest | 3 | 1,407 | 1,410 | — | 100% | 1,326 | 1,315 | 1,326 | — | 3,795 | 127.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 164 | 170 | — | 100% | 794 | 726 | 795 | — | 1,861 | 136.2 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 715 | 711 | 715 | — | 1,857 | 135.8 |
| rtk test npm test | 5 | 106 | 111 | — | 57% | 786 | 727 | 787 | — | 1,846 | 136.5 |
| rtk jest | 3 | 1,503 | 1,506 | — | 100% | 720 | 645 | 731 | — | 1,753 | 133.4 |
| raw npm test | 2 | 752 | 754 | — | 100% | 777 | 717 | 797 | — | 1,837 | 138.3 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 132 | 174 | — | 4/4 PNGs | 531 | 476 | 549 | — | 642 | 222.1 |
| agent-browser (12 calls) ¹ | 113 | 140 | 253 | — | 4/4 PNGs | 675 | 617 | 682 | — | 987 | 224.6 |
| agent-browser batch (1 call) | 119 | 140 | 259 | — | 4/4 PNGs | 630 | 617 | 644 | — | 961 | 224.2 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 308 | 297 | 310 | — | 518 | 219.6 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 330 | 316 | 335 | — | 569 | 218.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 476 | 468 | 541 | — | 844 | 223.0 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 491 | 448 | 500 | — | 826 | 220.9 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 103 | 103 | 103 | — | 1.6 | 117.3 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 303 | 293 | 304 | — | 536 | 219.7 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 508 | 502 | 514 | — | 823 | 221.0 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 477 | 444 | 482 | — | 806 | 221.2 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 323 | 315 | 333 | — | 570 | 219.9 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 532 | 520 | 552 | — | 895 | 222.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 536 | 465 | 552 | — | 879 | 222.1 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 332 | 313 | 337 | — | 582 | 226.4 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 549 | 506 | 552 | — | 879 | 229.1 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 547 | 499 | 551 | — | 888 | 227.4 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 2.3 | 6.1 |
| console | 1.6 | 6.8 |
| screenshot #card | 32.7 | 48.2 |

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
