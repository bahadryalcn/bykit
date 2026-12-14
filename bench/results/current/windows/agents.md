# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.25; commit: 65d469f + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 158.0.8127.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 43.4 | 37.2 | 71.9 | — | 51.3 | 2.3 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 66.6 | 31.8 | 154 | — | 40.2 | 3.6 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 118 | 88.9 | 351 | 1.8× | 129 | 3.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 397 | 300 | 764 | — | 246 | 6.0 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 259 | 231 | 388 | 3.9× | 203 | 6.0 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 46.4 | 33.7 | 91.0 | 0.7× | 31.2 | 3.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 31.7 | 25.1 | 33.0 | — | 24.6 | 4.9 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 28.3 | 27.0 | 31.5 | — | 22.3 | 4.8 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 96.7 | 57.4 | 329 | — | 33.5 | 3.0 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 84.8 | 50.5 | 187 | — | 37.9 | 3.0 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 99.9 | 62.9 | 332 | — | 40.2 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 19.6 | 16.7 | 24.0 | — | 17.9 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 53.3 | 41.7 | 63.4 | — | 37.9 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 47.4 | 43.5 | 50.3 | — | 26.8 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 124 | 78.2 | 181 | — | 91.5 | 2.2 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 89.8 | 58.9 | 169 | 0.7× | 55.8 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 159 | 118 | 197 | 1.3× | 96.0 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 92.3 | 82.3 | 138 | — | 143 | 2.9 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 67.8 | 58.0 | 203 | 0.7× | 75.9 | 2.2 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 143 | 104 | 183 | 1.6× | 107 | 2.6 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 75.8 | 72.3 | 191 | — | 138 | 3.2 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 50.1 | 41.9 | 52.3 | 0.7× | 53.6 | 3.2 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 156 | 142 | 167 | — | 152 | 3.2 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | — | 100% | 84.8 | 70.1 | 182 | — | 69.2 | 5.9 |
| rtk test | 7 | 118 | 125 | — | 14% | 132 | 109 | 152 | — | 82.6 | 5.9 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 120 | 114 | 131 | — | 93.8 | 5.9 |
| rtk summary | 7 | 121 | 128 | — | 57% | 163 | 146 | 274 | — | 161 | 5.9 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 48.2 | 45.8 | 58.1 | — | 37.9 | 5.9 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 101 | 62.6 | 231 | — | 422 | 5.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 92.0 | 56.7 | 201 | — | 431 | 6.1 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 220 | 122 | 281 | — | 469 | 4.0 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 1,865 | 1,385 | 1,980 | — | 1,547 | 8.7 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 1,723 | 1,052 | 1,866 | — | 1,357 | 6.1 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 64.6 | 60.0 | 189 | 0.7× | 337 | 4.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 29.5 | 27.1 | 104 | — | 26.8 | 5.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 31.2 | 26.0 | 33.1 | — | 31.2 | 5.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 56.0 | 43.3 | 154 | — | 33.5 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 48.0 | 40.7 | 133 | — | 33.5 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 45.3 | 39.2 | 51.4 | — | 29.0 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 19.9 | 17.3 | 21.2 | — | 8.9 | 1.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 51.0 | 41.5 | 87.0 | — | 31.2 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 48.7 | 43.2 | 129 | — | 33.5 | 2.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 80.3 | 76.5 | 178 | — | 154 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 59.2 | 55.4 | 67.0 | 0.7× | 64.7 | 12.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 118 | 103 | 171 | 1.5× | 118 | 12.5 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 99.3 | 90.5 | 200 | — | 194 | 13.2 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 74.5 | 69.9 | 146 | 0.8× | 112 | 12.5 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 126 | 117 | 257 | 1.3× | 129 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 74.8 | 63.1 | 164 | — | 127 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 51.0 | 42.5 | 54.8 | 0.7× | 40.2 | 5.8 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 170 | 139 | 258 | — | 156 | 5.8 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 155 | 163 | — | 100% | 73.9 | 59.9 | 144 | — | 53.6 | 5.9 |
| rtk test | 7 | 127 | 134 | — | 14% | 108 | 97.6 | 111 | — | 69.2 | 5.9 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 115 | 108 | 120 | — | 98.2 | 5.9 |
| rtk summary | 7 | 131 | 138 | — | 57% | 519 | 452 | 550 | — | 446 | 5.9 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 48.2 | 38.8 | 57.1 | — | 40.2 | 5.9 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 133 | 141 | — | 100% | 1,233 | 1,063 | 1,251 | — | 1,162 | 40.5 |
| rtk pytest | 3 | 191 | 194 | — | 100% | 1,230 | 1,122 | 1,293 | — | 1,147 | 40.2 |
| raw pytest | 4 | 448 | 452 | — | 100% | 1,177 | 1,113 | 1,183 | — | 1,147 | 40.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 137 | 143 | — | 100% | 132 | 128 | 136 | — | 128 | 3.2 |
| rtk cargo test | 4 | 214 | 218 | — | 100% | 179 | 166 | 275 | — | 172 | 4.3 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 102 | 96.9 | 107 | — | 109 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 788 | 770 | 799 | — | 1,650 | 229.4 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 929 | 801 | 962 | — | 1,594 | 228.6 |
| raw tsc | 5 | 80 | 85 | — | 100% | 771 | 695 | 792 | — | 1,556 | 228.6 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 341 | 296 | 410 | — | 422 | 87.3 |
| rtk lint eslint | 5 | 109 | 114 | — | 100% | 396 | 353 | 403 | — | 362 | 87.9 |
| raw eslint | 2 | 163 | 165 | — | 100% | 409 | 307 | 434 | — | 378 | 87.9 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | — | 100% | 1,089 | 1,027 | 1,115 | — | 6,997 | 139.6 |
| rtk vitest ¹ | 5 | 51 | 56 | — | 0% | 1,126 | 1,039 | 1,342 | — | 6,819 | 139.7 |
| raw vitest | 3 | 720 | 723 | — | 100% | 1,085 | 847 | 1,159 | — | 6,828 | 139.5 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 176 | 182 | — | 100% | 3,067 | 2,426 | 3,082 | — | 20,878 | 118.6 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 2,729 | 2,363 | 2,994 | — | 21,103 | 118.8 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 2,827 | 2,256 | 3,133 | — | 21,003 | 118.1 |
| rtk jest | 3 | 1,702 | 1,705 | — | 100% | 2,708 | 1,742 | 3,028 | — | 21,053 | 118.3 |
| raw npm test | 2 | 558 | 560 | — | 100% | 3,762 | 2,054 | 3,770 | — | 20,891 | 118.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | — | 4/4 PNGs | 1,339 | 1,160 | 1,496 | — | 2,869 | 115.9 |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | — | 4/4 PNGs | 1,481 | 1,408 | 1,491 | — | 3,981 | 128.9 |
| agent-browser batch (1 call) | 119 | 180 | 299 | — | 4/4 PNGs | 1,288 | 1,266 | 1,383 | — | 3,584 | 126.8 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 753 | 684 | 759 | — | 2,044 | 79.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 1,048 | 852 | 1,122 | — | 2,562 | 103.8 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 1,243 | 1,052 | 1,422 | — | 3,584 | 109.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 1,088 | 1,064 | 1,219 | — | 3,272 | 105.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 233 | 134 | 302 | — | 87.5 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 887 | 678 | 927 | — | 2,178 | 78.7 |
| agent-browser (4 calls) | 32 | 160 | 192 | — | 100% | 1,380 | 1,098 | 1,429 | — | 3,772 | 110.3 |
| agent-browser batch (1 call) | 34 | 157 | 191 | — | 100% | 2,377 | 1,069 | 3,193 | — | 3,806 | 131.7 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 885 | 727 | 1,608 | — | 2,503 | 60.1 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,299 | 1,267 | 1,948 | — | 4,369 | 108.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 1,339 | 1,185 | 1,415 | — | 3,969 | 107.4 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 927 | 917 | 960 | — | 2,750 | 115.3 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,305 | 1,215 | 1,353 | — | 4,216 | 108.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,129 | 1,038 | 1,138 | — | 3,547 | 106.2 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 31.9 | 32.1 |
| console | 29.6 | 33.7 |
| screenshot #card | 51.2 | 53.4 |

#### Tasks only one side has a command for

**Windows x64, local host**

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
