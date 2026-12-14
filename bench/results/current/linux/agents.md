# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Ubuntu 26.04.1 LTS, kernel 7.0.0-1020-azure; machine: x86_64; logical CPUs: 4; bykit: bykit 0.4.27; commit: 3f4949d; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1; python: 3.12.16; node: v24.22.3; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: google-chrome Google Chrome 158.0.8127.88
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 3.9 | 3.8 | 4.1 | — | 5.1 | 110.0 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 4.0 | 3.6 | 4.1 | — | 3.7 | 110.0 |
| rtk rg -n | 8 | 1,858 | 1,866 | +32% | 9/9 runs | 12.9 | 11.8 | 13.4 | 3.2× | 11.4 | 110.0 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 24.1 | 22.4 | 25.2 | — | 17.8 | 110.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 14.1 | 12.5 | 15.2 | 3.5× | 12.3 | 110.0 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +32% | 9/9 runs | 5.7 | 5.6 | 7.0 | 1.4× | 6.3 | 110.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 9.0 | 8.6 | 9.2 | — | 8.7 | 110.4 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 8.6 | 8.3 | 9.0 | — | 8.4 | 110.4 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 10.2 | 6.9 | 13.7 | — | 5.8 | 110.4 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 9.2 | 6.6 | 9.9 | — | 5.4 | 110.4 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 9.1 | 5.6 | 11.5 | — | 4.3 | 110.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.2 | 2.1 | 2.3 | — | 1.9 | 110.4 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 20.9 | 11.1 | 25.4 | — | 4.8 | 110.4 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 19.2 | 11.4 | 23.5 | — | 4.6 | 110.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 6.9 | 6.2 | 6.9 | — | 5.9 | 110.4 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 4.0 | 3.7 | 4.5 | 0.6× | 3.8 | 110.4 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 21.0 | 15.4 | 26.9 | 3.1× | 9.7 | 110.4 |

#### Change counts (8 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 7.0 | 6.3 | 8.0 | — | 8.6 | 110.4 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 4.3 | 4.0 | 4.8 | 0.6× | 4.1 | 110.4 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 19.1 | 13.9 | 20.6 | 2.7× | 9.6 | 110.4 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 4.5 | 4.1 | 4.8 | — | 5.5 | 110.4 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 1.8 | 1.6 | 2.0 | 0.4× | 1.5 | 110.4 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 11.6 | 10.9 | 14.3 | — | 8.4 | 110.4 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | — | 100% | 14.9 | 14.8 | 15.0 | — | 14.6 | 110.4 |
| rtk test | 7 | 118 | 125 | — | 14% | 21.4 | 20.9 | 37.2 | — | 19.2 | 110.4 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 22.0 | 20.6 | 31.3 | — | 22.0 | 110.4 |
| rtk summary | 7 | 117 | 124 | — | 57% | 32.6 | 30.5 | 47.8 | — | 31.5 | 110.4 |
| raw output | 4 | 6,035 | 6,039 | — | 100% | 11.2 | 11.0 | 11.5 | — | 11.0 | 110.4 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 20.1 | 19.0 | 20.5 | — | 46.0 | 114.0 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 15.0 | 14.6 | 15.5 | — | 41.5 | 114.0 |
| rtk rg -n | 8 | 4,720 | 4,728 | — | 0/9 runs | 35.8 | 33.7 | 37.7 | — | 63.8 | 114.0 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 101 | 99.4 | 102 | — | 98.1 | 114.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 72.7 | 71.9 | 72.9 | — | 71.3 | 114.0 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 9/9 runs | 16.9 | 16.4 | 17.5 | 1.1× | 49.7 | 114.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 11.7 | 11.6 | 12.0 | — | 11.4 | 114.1 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 11.1 | 10.9 | 11.2 | — | 10.9 | 114.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 7.9 | 6.9 | 8.0 | — | 6.5 | 114.1 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 8.6 | 8.2 | 9.2 | — | 7.1 | 114.1 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 6.8 | 5.3 | 7.2 | — | 4.6 | 114.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 2.1 | 2.0 | 2.3 | — | 1.8 | 114.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 6.0 | 4.9 | 6.6 | — | 4.3 | 114.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 6.1 | 5.2 | 7.4 | — | 4.4 | 114.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 9.2 | 7.3 | 9.3 | — | 13.8 | 114.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 5.9 | 5.2 | 6.4 | 0.6× | 11.0 | 114.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 14.1 | 13.1 | 14.9 | 1.5× | 18.0 | 114.5 |

#### Change counts (60 files)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 14.5 | 12.0 | 15.7 | — | 25.9 | 114.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 9.5 | 8.8 | 10.6 | 0.7× | 14.7 | 114.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 22.8 | 18.8 | 23.4 | 1.6× | 21.8 | 114.5 |

#### Unified patch (one changed file)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 5.7 | 4.2 | 5.8 | — | 7.1 | 114.6 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 2.5 | 2.3 | 2.8 | 0.4× | 2.7 | 114.6 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 22.1 | 21.2 | 26.4 | — | 10.8 | 114.6 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 20.8 | 20.5 | 21.7 | — | 20.2 | 114.6 |
| rtk test | 7 | 127 | 134 | — | 14% | 33.4 | 27.8 | 41.8 | — | 29.1 | 114.6 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 41.8 | 38.2 | 56.0 | — | 45.0 | 114.6 |
| rtk summary | 7 | 127 | 134 | — | 57% | 246 | 239 | 252 | — | 242 | 114.6 |
| raw output | 4 | 108,039 | 108,043 | — | 100% | 14.4 | 14.1 | 14.6 | — | 14.1 | 114.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 124 | 132 | — | 100% | 323 | 322 | 329 | — | 327 | 114.6 |
| rtk pytest | 3 | 190 | 193 | — | 100% | 332 | 325 | 333 | — | 332 | 114.6 |
| raw pytest | 4 | 405 | 409 | — | 100% | 321 | 320 | 324 | — | 322 | 114.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 127 | 133 | — | 100% | 26.3 | 26.1 | 27.4 | — | 35.8 | 114.6 |
| rtk cargo test | 4 | 216 | 220 | — | 100% | 38.4 | 37.9 | 39.3 | — | 48.8 | 114.6 |
| raw cargo test | 2 | 3,006 | 3,008 | — | 100% | 23.4 | 22.7 | 23.7 | — | 33.9 | 114.6 |

#### TypeScript: tsc on 40 files, 3 errors

**linux x86_64, GitHub-hosted runner**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 807 | 785 | 808 | — | 1,616 | 244.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 816 | 803 | 817 | — | 1,629 | 247.3 |
| raw tsc | 5 | 77 | 82 | — | 100% | 808 | 797 | 818 | — | 1,620 | 244.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | — | 100% | 179 | 177 | 180 | — | 234 | 114.6 |
| rtk lint eslint | 5 | 106 | 111 | — | 100% | 187 | 186 | 187 | — | 238 | 114.6 |
| raw eslint | 2 | 121 | 123 | — | 100% | 184 | 174 | 187 | — | 238 | 114.6 |

#### Vitest: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 723 | 730 | — | 100% | 1,564 | 1,546 | 1,573 | — | 4,482 | 125.5 |
| rtk vitest ¹ | 5 | 40 | 45 | — | 0% | 1,577 | 1,564 | 1,591 | — | 4,501 | 122.8 |
| raw vitest | 3 | 1,403 | 1,406 | — | 100% | 1,572 | 1,544 | 1,572 | — | 4,503 | 124.2 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**linux x86_64, GitHub-hosted runner**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 164 | 170 | — | 100% | 902 | 865 | 909 | — | 2,209 | 136.1 |
| rtk npm test | 4 | 740 | 744 | — | 100% | 887 | 882 | 893 | — | 2,196 | 135.4 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 895 | 871 | 908 | — | 2,204 | 134.7 |
| rtk jest | 3 | 1,500 | 1,503 | — | 100% | 808 | 793 | 817 | — | 2,087 | 133.0 |
| raw npm test | 2 | 752 | 754 | — | 100% | 891 | 875 | 894 | — | 2,193 | 132.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**linux x86_64, GitHub-hosted runner**

5 timed runs after 1 warmup; both tools drive `google-chrome`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 131 | 173 | — | 4/4 PNGs | 993 | 588 | 1,003 | — | 1,002 | 232.5 |
| agent-browser (12 calls) ¹ | 113 | 136 | 249 | — | 4/4 PNGs | 1,053 | 803 | 1,306 | — | 1,451 | 232.7 |
| agent-browser batch (1 call) | 119 | 136 | 255 | — | 4/4 PNGs | 1,148 | 874 | 1,298 | — | 1,380 | 233.6 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 445 | 405 | 484 | — | 778 | 231.8 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 432 | 424 | 479 | — | 856 | 230.2 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 708 | 611 | 712 | — | 1,168 | 231.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 658 | 616 | 845 | — | 1,178 | 232.1 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 104 | 104 | 104 | — | 2.3 | 115.9 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 464 | 436 | 492 | — | 788 | 231.6 |
| agent-browser (4 calls) | 32 | 158 | 190 | — | 100% | 782 | 639 | 1,003 | — | 1,233 | 231.8 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 763 | 626 | 874 | — | 1,154 | 231.8 |

#### Accessibility tree of the whole page

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 742 | 425 | 974 | — | 820 | 230.9 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,302 | 769 | 1,639 | — | 1,287 | 231.6 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,322 | 625 | 4,726 | — | 1,244 | 231.1 |

#### Accessibility tree of one form

**linux x86_64, GitHub-hosted runner**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 686 | 515 | 1,161 | — | 808 | 230.3 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 816 | 753 | 955 | — | 1,240 | 233.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 945 | 693 | 1,591 | — | 1,239 | 232.0 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**linux x86_64, GitHub-hosted runner**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 3.8 | 8.6 |
| console | 2.8 | 9.2 |
| screenshot #card | 32.8 | 48.4 |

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
