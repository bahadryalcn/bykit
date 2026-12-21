# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.33; commit: e0a11dc + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chrome.exe 159.0.8154.108
- tokens: tiktoken o200k_base; CLI rows: median of 7 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | — | 9/9 runs | 16.3 | 14.8 | 20.3 | — | 15.6 | 1.6 |
| bykit find --all | 8 | 1,402 | 1,410 | base | 9/9 runs | 16.3 | 14.3 | 17.3 | — | 6.7 | 1.8 |
| rtk rg -n | 8 | 2,026 | 2,034 | +44% | 9/9 runs | 37.3 | 36.7 | 40.9 | 2.3× | 26.8 | 2.9 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | — | 0/9 runs | 114 | 111 | 117 | — | 93.8 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +33% | 9/9 runs | 96.8 | 90.7 | 102 | 5.9× | 82.6 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +44% | 9/9 runs | 18.0 | 16.1 | 18.8 | 1.1× | 8.9 | 3.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | — | 100% | 11.4 | 10.9 | 11.8 | — | 4.5 | 1.6 |
| bykit read --outline --all | 11 | 710 | 721 | — | 100% | 10.8 | 10.5 | 11.3 | — | 4.5 | 1.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | — | 22% | 22.6 | 21.2 | 25.0 | — | 15.6 | 2.7 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | — | 0% | 22.4 | 21.0 | 23.7 | — | 20.1 | 2.8 |
| rtk read (default) | 7 | 12,154 | 12,161 | — | 100% | 21.3 | 20.4 | 23.4 | — | 4.5 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 9.3 | 8.9 | 9.7 | — | 6.7 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 20.9 | 19.0 | 23.0 | — | 13.4 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 20.1 | 19.0 | 24.3 | — | 13.4 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 83 | 91 | base | 9/9 runs | 34.2 | 30.7 | 35.6 | — | 26.8 | 2.1 |
| bykit diff --tree --all | 7 | 57 | 64 | -30% | 9/9 runs | 33.7 | 32.5 | 36.7 | 1.0× | 24.6 | 2.1 |
| git diff --name-only | 5 | 79 | 84 | -8% | 9/9 runs | 32.6 | 30.3 | 33.1 | 1.0× | 24.6 | 2.1 |
| rtk git diff --name-only | 7 | 79 | 86 | -5% | 9/9 runs | 60.0 | 55.2 | 70.2 | 1.8× | 84.8 | 2.5 |

#### Change counts (8 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 97 | 102 | base | 9/9 runs | 41.3 | 37.3 | 54.8 | — | 114 | 2.1 |
| git diff --numstat | 5 | 103 | 108 | +6% | 9/9 runs | 34.2 | 32.1 | 35.9 | 0.8× | 26.8 | 2.1 |
| rtk git diff --numstat | 7 | 103 | 110 | +8% | 9/9 runs | 59.3 | 57.3 | 72.6 | 1.4× | 105 | 2.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 27.3 | 26.0 | 28.3 | — | 20.1 | 3.1 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 27.8 | 26.6 | 29.3 | 1.0× | 22.3 | 3.1 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 27.6 | 25.1 | 29.3 | 1.0× | 17.9 | 3.1 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 86.1 | 79.0 | 95.7 | — | 69.2 | 3.1 |

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | — | 100% | 42.0 | 41.2 | 44.4 | — | 35.7 | 5.8 |
| rtk test | 7 | 118 | 125 | — | 14% | 58.9 | 52.2 | 292 | — | 78.1 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | — | 57% | 55.0 | 51.0 | 56.4 | — | 89.3 | 5.8 |
| rtk summary | 7 | 121 | 128 | — | 57% | 88.0 | 79.4 | 89.9 | — | 89.3 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | — | 100% | 28.1 | 26.2 | 28.9 | — | 22.3 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | — | 0/9 runs | 45.7 | 44.1 | 48.4 | — | 228 | 4.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 9/9 runs | 41.6 | 35.6 | 43.8 | — | 228 | 4.0 |
| rtk rg -n | 8 | 5,054 | 5,062 | — | 0/9 runs | 102 | 90.5 | 107 | — | 364 | 4.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | — | 0/9 runs | 890 | 863 | 909 | — | 788 | 8.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | — | 0/9 runs | 806 | 783 | 835 | — | 786 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 9/9 runs | 44.4 | 42.2 | 48.7 | 1.1× | 317 | 4.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | — | 100% | 13.4 | 11.8 | 15.0 | — | 8.9 | 2.4 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | — | 100% | 12.3 | 10.9 | 13.8 | — | 2.2 | 2.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | — | 0% | 32.8 | 31.1 | 34.6 | — | 24.6 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | — | 0% | 33.3 | 32.0 | 35.1 | — | 22.3 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | — | 100% | 32.7 | 30.9 | 34.0 | — | 13.4 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 9/9 runs | 10.2 | 9.5 | 11.2 | — | 6.7 | 1.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | — | 0/9 runs | 31.6 | 30.5 | 32.4 | — | 13.4 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | — | 0/9 runs | 31.3 | 29.5 | 32.7 | — | 11.2 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### Changed paths (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --name-only --all | 8 | 645 | 653 | base | 9/9 runs | 42.2 | 40.6 | 42.8 | — | 62.5 | 12.4 |
| bykit diff --tree --all | 7 | 432 | 439 | -33% | 9/9 runs | 42.6 | 41.6 | 44.8 | 1.0× | 67.0 | 12.5 |
| git diff --name-only | 5 | 639 | 644 | -1% | 9/9 runs | 39.5 | 37.7 | 41.6 | 0.9× | 82.6 | 12.5 |
| rtk git diff --name-only | 7 | 639 | 646 | -1% | 9/9 runs | 80.3 | 73.5 | 87.2 | 1.9× | 89.3 | 12.4 |

#### Change counts (60 files)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --all | 5 | 691 | 696 | base | 9/9 runs | 60.0 | 54.1 | 70.6 | — | 100 | 12.5 |
| git diff --numstat | 5 | 819 | 824 | +18% | 9/9 runs | 52.7 | 51.2 | 56.0 | 0.9× | 87.1 | 12.4 |
| rtk git diff --numstat | 7 | 819 | 826 | +19% | 9/9 runs | 95.7 | 87.5 | 102 | 1.6× | 121 | 12.5 |

#### Unified patch (one changed file)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff --file src/features/badge0/Table107.tsx --all | 16 | 226 | 242 | base | 9/9 runs | 32.2 | 29.1 | 39.7 | — | 60.3 | 5.7 |
| bykit diff -f src/features/badge0/Table107.tsx | 14 | 222 | 236 | -2% | 9/9 runs | 37.8 | 28.9 | 269 | 1.2× | 35.7 | 5.8 |
| git diff -- src/features/badge0/Table107.tsx | 12 | 222 | 234 | -3% | 9/9 runs | 30.0 | 26.4 | 31.1 | 0.9× | 20.1 | 5.8 |
| rtk git diff -- src/features/badge0/Table107.tsx | 14 | 209 | 223 | — | 0/9 runs | 116 | 96.7 | 344 | — | 199 | 5.7 |

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | — | 100% | 45.2 | 40.7 | 47.6 | — | 42.4 | 5.8 |
| rtk test | 7 | 127 | 134 | — | 14% | 86.9 | 74.8 | 107 | — | 46.9 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | — | 57% | 83.2 | 78.7 | 88.8 | — | 60.3 | 5.8 |
| rtk summary | 7 | 131 | 138 | — | 57% | 361 | 350 | 591 | — | 379 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | — | 100% | 28.5 | 28.3 | 29.1 | — | 33.5 | 5.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 132 | 140 | — | 100% | 770 | 756 | 800 | — | 756 | 45.8 |
| rtk pytest | 3 | 192 | 195 | — | 100% | 813 | 784 | 814 | — | 756 | 45.6 |
| raw pytest | 4 | 448 | 452 | — | 100% | 779 | 751 | 891 | — | 728 | 46.0 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 136 | 142 | — | 100% | 90.5 | 86.8 | 90.8 | — | 96.9 | 3.2 |
| rtk cargo test | 4 | 215 | 219 | — | 100% | 131 | 121 | 135 | — | 122 | 4.3 |
| raw cargo test | 2 | 2,998 | 3,000 | — | 100% | 74.8 | 69.8 | 324 | — | 188 | 3.2 |

#### TypeScript: tsrs on 40 files, 3 errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsrs | 9 | 72 | 81 | — | 100% | 149 | 149 | 394 | — | 266 | 176.4 |
| raw tsrs | 5 | 77 | 82 | — | 100% | 136 | 127 | 138 | — | 184 | 176.7 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows x64, local host**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | — | 100% | 596 | 571 | 834 | — | 1,369 | 228.8 |
| rtk tsc | 7 | 112 | 119 | — | 100% | 612 | 577 | 675 | — | 1,300 | 229.2 |
| raw tsc | 5 | 80 | 85 | — | 100% | 608 | 558 | 620 | — | 1,181 | 228.6 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | — | 100% | 243 | 239 | 249 | — | 291 | 88.4 |
| rtk lint eslint | 5 | 108 | 113 | — | 100% | 284 | 277 | 409 | — | 375 | 88.4 |
| raw eslint | 2 | 163 | 165 | — | 100% | 228 | 223 | 230 | — | 284 | 88.7 |

#### Vitest: 30 test files, 3 failing

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 155 | 162 | — | 100% | 931 | 882 | 933 | — | 4,928 | 142.4 |
| rtk vitest ¹ | 5 | 51 | 56 | — | 0% | 983 | 928 | 1,000 | — | 4,997 | 142.0 |
| raw vitest | 3 | 720 | 723 | — | 100% | 930 | 902 | 937 | — | 4,891 | 142.7 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows x64, local host**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 175 | 181 | — | 100% | 1,719 | 1,673 | 1,820 | — | 15,859 | 118.3 |
| rtk npm test | 4 | 546 | 550 | — | 100% | 1,739 | 1,687 | 1,883 | — | 16,116 | 118.3 |
| rtk test npm test | 5 | 105 | 110 | — | 57% | 1,807 | 1,642 | 1,857 | — | 16,009 | 118.4 |
| rtk jest | 3 | 2,013 | 2,016 | — | 100% | 1,482 | 1,408 | 1,485 | — | 15,659 | 118.6 |
| raw npm test | 2 | 558 | 560 | — | 100% | 1,694 | 1,615 | 1,715 | — | 15,931 | 118.4 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows x64, local host**

5 timed runs after 1 warmup; both tools drive `chrome.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | — | 4/4 PNGs | 971 | 945 | 1,028 | — | 2,328 | 115.5 |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | — | 4/4 PNGs | 1,381 | 1,006 | 1,775 | — | 3,000 | 129.9 |
| agent-browser batch (1 call) | 119 | 180 | 299 | — | 4/4 PNGs | 1,095 | 912 | 1,134 | — | 2,838 | 129.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | — | 100% | 611 | 499 | 731 | — | 1,650 | 43.4 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | — | 100% | 539 | 499 | 665 | — | 1,719 | 60.3 |
| agent-browser (6 calls) | 36 | 52 | 88 | — | 100% | 896 | 779 | 1,031 | — | 2,797 | 111.3 |
| agent-browser batch (1 call) | 37 | 52 | 89 | — | 100% | 836 | 649 | 967 | — | 2,488 | 95.3 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | — | 50% | 125 | 123 | 129 | — | 81.2 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | — | 100% | 641 | 559 | 663 | — | 1,666 | 79.8 |
| agent-browser (4 calls) | 32 | 155 | 187 | — | 100% | 838 | 807 | 1,136 | — | 2,825 | 113.3 |
| agent-browser batch (1 call) | 34 | 156 | 190 | — | 100% | 894 | 815 | 1,409 | — | 2,712 | 106.9 |

#### Accessibility tree of the whole page

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | — | 100% | 603 | 564 | 822 | — | 1,728 | 79.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | — | 100% | 1,015 | 863 | 1,098 | — | 2,972 | 140.5 |
| agent-browser batch (1 call) | 33 | 147 | 180 | — | 100% | 887 | 817 | 894 | — | 2,391 | 106.6 |

#### Accessibility tree of one form

**Windows x64, local host**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | — | 100% | 826 | 742 | 940 | — | 1,922 | 89.7 |
| agent-browser (4 calls) | 36 | 95 | 131 | — | 100% | 1,090 | 898 | 1,730 | — | 2,872 | 116.3 |
| agent-browser batch (1 call) | 37 | 95 | 132 | — | 100% | 1,108 | 805 | 1,137 | — | 2,800 | 108.3 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows x64, local host**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 16.1 | 17.3 |
| console | 14.3 | 16.6 |
| screenshot #card | 34.3 | 37.9 |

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
