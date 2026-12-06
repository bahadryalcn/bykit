# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.1; commit: 6b6a9b9 + bench changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- tokens: tiktoken o200k_base; CLI rows: median of 5 runs after 1 warmups, arms interleaved; browser rows: 3 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 7.9 | 7.0 | 8.5 | 1.0× | 10.0 | 8.0 |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 7.9 | 6.9 | 8.4 | — | 9.7 | 7.8 |
| rtk rg -n | 8 | 1,858 | 1,866 | +19% | 100% | 17.7 | 16.9 | 17.7 | 2.2× | 19.1 | 10.3 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +238% | 0% | 52.2 | 51.7 | 55.4 | 6.6× | 17.0 | 11.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +19% | 100% | 19.8 | 18.1 | 20.2 | 2.5× | 10.0 | 10.5 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +19% | 100% | 7.8 | 7.2 | 8.0 | 1.0× | 14.6 | 4.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | base | 100% | 9.4 | 9.2 | 9.6 | — | 6.0 | 10.0 |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 8.5 | 8.1 | 8.6 | 0.9× | 5.8 | 10.1 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -20% | 22% | 12.2 | 10.8 | 12.7 | 1.3× | 5.5 | 10.4 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1306% | 0% | 11.3 | 11.1 | 11.5 | 1.2× | 5.3 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1463% | 100% | 10.0 | 9.9 | 11.6 | 1.1× | 4.5 | 8.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 3.4 | 3.1 | 3.7 | — | 1.1 | 7.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 10.7 | 10.5 | 11.0 | 3.1× | 4.8 | 9.5 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 11.5 | 10.3 | 11.6 | 3.3× | 4.5 | 9.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 9.1 | 8.9 | 9.1 | — | 8.3 | 6.9 |
| rtk git diff | 4 | 2,372 | 2,376 | +1550% | 100% files named | 18.3 | 17.6 | 18.6 | 2.0× | 7.0 | 10.2 |
| rtk git status ¹ | 4 | 90 | 94 | -35% | 100% files named | 16.8 | 16.0 | 17.5 | 1.9× | 7.7 | 9.3 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +0% | 100% files named | 4.4 | 4.3 | 4.7 | 0.5× | 1.9 | 4.7 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 680 | 688 | base | 100% | 23.5 | 21.8 | 24.8 | — | 19.5 | 11.4 |
| rtk test | 7 | 118 | 125 | -82% | 14% | 24.8 | 24.3 | 26.4 | 1.1× | 16.3 | 10.6 |
| rtk err | 7 | 4,507 | 4,514 | +556% | 57% | 25.9 | 24.5 | 26.5 | 1.1× | 18.7 | 11.0 |
| rtk summary | 7 | 111 | 118 | -83% | 57% | 32.8 | 30.7 | 32.9 | 1.4× | 23.3 | 10.5 |
| raw output | 4 | 6,035 | 6,039 | +778% | 100% | 10.5 | 10.1 | 10.7 | 0.4× | 9.4 | 8.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 13.4 | 12.0 | 13.6 | 1.1× | 60.5 | 8.5 |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 12.2 | 12.1 | 12.3 | — | 57.0 | 8.5 |
| rtk rg -n | 8 | 4,720 | 4,728 | -85% | 12% | 48.7 | 45.7 | 49.2 | 4.0× | 102 | 11.7 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -83% | 0% | 136 | 132 | 144 | 11.1× | 102 | 17.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -85% | 12% | 88.3 | 85.8 | 89.6 | 7.2× | 78.1 | 11.8 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +21% | 100% | 24.5 | 21.0 | 24.5 | 2.0× | 90.3 | 5.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | -74% | 18% | 11.5 | 11.2 | 12.1 | 1.0× | 7.9 | 10.0 |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 11.1 | 10.4 | 12.0 | — | 7.9 | 10.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -93% | 0% | 11.9 | 11.5 | 12.3 | 1.1× | 5.6 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1373% | 0% | 12.8 | 12.4 | 12.9 | 1.1× | 6.3 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1526% | 100% | 10.9 | 10.6 | 11.1 | 1.0× | 5.0 | 9.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 3.3 | 3.1 | 3.7 | — | 1.7 | 7.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 10.8 | 10.7 | 10.9 | 3.3× | 4.4 | 9.3 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 10.9 | 10.1 | 12.1 | 3.3× | 4.3 | 9.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 19.4 | 14.0 | 19.8 | — | 21.7 | 7.0 |
| rtk git diff | 4 | 7,929 | 7,933 | +643% | 100% files named | 32.7 | 31.8 | 33.7 | 1.7× | 23.9 | 10.2 |
| rtk git status ¹ | 4 | 702 | 706 | -34% | 100% files named | 31.2 | 29.7 | 31.4 | 1.6× | 21.7 | 9.4 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | -9% | 100% files named | 10.5 | 10.3 | 10.6 | 0.5× | 6.5 | 5.5 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 745 | 753 | base | 100% | 29.2 | 23.7 | 29.4 | — | 23.9 | 11.6 |
| rtk test | 7 | 127 | 134 | -82% | 14% | 30.5 | 29.7 | 33.0 | 1.0× | 23.8 | 11.9 |
| rtk err | 7 | 82,504 | 82,511 | +10858% | 57% | 37.7 | 37.0 | 39.9 | 1.3× | 34.7 | 12.7 |
| rtk summary | 7 | 121 | 128 | -83% | 57% | 191 | 180 | 192 | 6.5× | 180 | 12.0 |
| raw output | 4 | 108,039 | 108,043 | +14248% | 100% | 13.1 | 12.3 | 14.0 | 0.4× | 10.5 | 8.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 113 | 121 | base | 100% | 357 | 334 | 379 | — | 359 | 36.8 |
| rtk pytest | 3 | 192 | 195 | +61% | 100% | 377 | 339 | 385 | 1.1× | 364 | 36.0 |
| raw pytest | 4 | 390 | 394 | +226% | 100% | 358 | 341 | 363 | 1.0× | 360 | 36.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 128 | 134 | base | 100% | 58.7 | 54.2 | 59.0 | — | 61.2 | 18.1 |
| rtk cargo test | 4 | 213 | 217 | +62% | 100% | 64.7 | 64.5 | 65.0 | 1.1× | 67.0 | 18.0 |
| raw cargo test | 2 | 2,994 | 2,996 | +2136% | 100% | 44.2 | 42.5 | 44.3 | 0.8× | 43.5 | 18.0 |

#### TypeScript: tsc on 40 files, 3 errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 113 | 122 | base | 100% | 812 | 781 | 886 | — | 1,550 | 245.3 |
| rtk tsc | 7 | 112 | 119 | -2% | 100% | 791 | 765 | 854 | 1.0× | 1,539 | 248.6 |
| raw tsc | 5 | 77 | 82 | -33% | 100% | 819 | 765 | 842 | 1.0× | 1,524 | 245.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 109 | 115 | base | 100% | 215 | 199 | 222 | — | 263 | 86.5 |
| rtk lint eslint | 5 | 110 | 115 | +0% | 100% | 200 | 195 | 203 | 0.9× | 241 | 86.2 |
| raw eslint | 2 | 127 | 129 | +12% | 100% | 183 | 173 | 187 | 0.8× | 233 | 86.5 |

#### Vitest: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 146 | 153 | base | 100% | 546 | 539 | 548 | — | 4,373 | 123.9 |
| rtk vitest ¹ | 5 | 42 | 47 | -69% | 0% | 540 | 502 | 545 | 1.0× | 4,355 | 125.9 |
| raw vitest | 3 | 711 | 714 | +367% | 100% | 525 | 509 | 538 | 1.0× | 4,272 | 127.3 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 154 | 160 | base | 100% | 1,083 | 955 | 1,146 | — | 16,922 | 96.5 |
| rtk npm test | 4 | 551 | 555 | +247% | 100% | 1,036 | 990 | 1,047 | 1.0× | 16,959 | 96.3 |
| rtk test npm test | 5 | 107 | 112 | -30% | 57% | 1,062 | 965 | 1,134 | 1.0× | 16,628 | 96.3 |
| rtk jest | 3 | 1,311 | 1,314 | +721% | 100% | 909 | 877 | 944 | 0.8× | 16,181 | 96.3 |
| raw npm test | 2 | 563 | 565 | +253% | 100% | 974 | 929 | 1,061 | 0.9× | 16,048 | 96.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

3 timed runs after 1 warmup; both tools drive `chromium-bench`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | base | 4/4 PNGs | 619 | 600 | 641 | — | 730 | 217.0 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | +47% | 4/4 PNGs | 1,063 | 1,053 | 1,142 | 1.7× | — | — |
| agent-browser batch (1 call) | 119 | 144 | 263 | +50% | 4/4 PNGs | 664 | 651 | 666 | 1.1× | — | — |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 360 | 355 | 376 | — | 526 | 211.7 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 454 | 369 | 1,078 | 1.3× | — | — |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 724 | 711 | 726 | 2.0× | — | — |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 554 | 546 | 862 | 1.5× | — | — |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 139 | 138 | 139 | 0.4× | — | — |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 328 | 321 | 337 | — | 504 | 209.5 |
| agent-browser (4 calls) | 32 | 158 | 190 | +13% | 100% | 640 | 632 | 651 | 2.0× | — | — |
| agent-browser batch (1 call) | 34 | 155 | 189 | +12% | 100% | 531 | 522 | 538 | 1.6× | — | — |

#### Accessibility tree of the whole page

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 312 | 309 | 385 | — | 495 | 210.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 672 | 647 | 682 | 2.2× | — | — |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 538 | 536 | 544 | 1.7× | — | — |

#### Accessibility tree of one form

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 474 | 396 | 496 | — | 605 | 211.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 851 | 652 | 881 | 1.8× | — | — |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 614 | 564 | 754 | 1.3× | — | — |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 39.0 | 15.6 |
| console | 34.6 | 16.4 |
| screenshot #card | 67.4 | 60.2 |

#### Tasks only one side has a command for

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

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
