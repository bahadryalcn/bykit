# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.1; commit: 6b6a9b9 + bench changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 6.9 | 5.9 | 7.9 | 1.1× | 9.8 | 110.1 |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 6.3 | 5.6 | 7.9 | — | 9.7 | 110.1 |
| rtk rg -n | 8 | 1,858 | 1,866 | +19% | 100% | 16.3 | 14.8 | 16.7 | 2.6× | 18.4 | 110.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +238% | 0% | 53.8 | 48.8 | 62.8 | 8.5× | 17.8 | 110.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +19% | 100% | 17.1 | 15.9 | 20.9 | 2.7× | 10.4 | 110.1 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +19% | 100% | 6.7 | 5.5 | 7.8 | 1.1× | 13.3 | 110.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | base | 100% | 7.7 | 7.0 | 8.4 | — | 7.4 | 110.1 |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 7.6 | 7.2 | 9.0 | 1.0× | 7.6 | 110.1 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -20% | 22% | 11.3 | 9.8 | 12.8 | 1.5× | 5.4 | 110.1 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1306% | 0% | 11.0 | 9.8 | 13.1 | 1.4× | 5.6 | 110.1 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1463% | 100% | 9.5 | 8.9 | 11.0 | 1.2× | 4.4 | 110.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 2.5 | 1.8 | 2.8 | — | 2.1 | 110.1 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 9.5 | 8.2 | 12.7 | 3.8× | 4.4 | 110.1 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 9.7 | 8.3 | 10.6 | 3.9× | 4.3 | 110.1 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 8.3 | 7.9 | 9.2 | — | 8.8 | 110.1 |
| rtk git diff | 4 | 2,372 | 2,376 | +1550% | 100% files named | 17.0 | 14.6 | 18.2 | 2.1× | 8.3 | 110.1 |
| rtk git status ¹ | 4 | 90 | 94 | -35% | 100% files named | 16.0 | 14.7 | 17.9 | 1.9× | 7.2 | 110.1 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +0% | 100% files named | 3.6 | 2.7 | 4.0 | 0.4× | 3.2 | 110.1 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 679 | 687 | base | 100% | 22.9 | 20.4 | 27.8 | — | 21.6 | 110.1 |
| rtk test | 7 | 118 | 125 | -82% | 14% | 27.3 | 24.8 | 29.5 | 1.2× | 18.6 | 110.1 |
| rtk err | 7 | 4,507 | 4,514 | +557% | 57% | 28.3 | 25.6 | 29.7 | 1.2× | 21.1 | 110.1 |
| rtk summary | 7 | 111 | 118 | -83% | 57% | 32.4 | 29.6 | 35.5 | 1.4× | 25.7 | 110.1 |
| raw output | 4 | 6,035 | 6,039 | +779% | 100% | 10.5 | 8.9 | 12.8 | 0.5× | 10.4 | 110.1 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 13.3 | 12.1 | 15.4 | 1.0× | 65.7 | 112.1 |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 13.0 | 12.0 | 17.1 | — | 66.4 | 112.1 |
| rtk rg -n | 8 | 4,720 | 4,728 | -85% | 12% | 49.9 | 45.4 | 56.1 | 3.8× | 116 | 112.1 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -83% | 0% | 145 | 134 | 165 | 11.1× | 114 | 112.1 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -85% | 12% | 97.0 | 92.8 | 124 | 7.4× | 96.4 | 112.1 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +21% | 100% | 27.5 | 22.7 | 30.4 | 2.1× | 104 | 112.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | -74% | 18% | 11.6 | 8.9 | 12.4 | 1.0× | 10.5 | 112.1 |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 11.1 | 9.3 | 11.8 | — | 10.2 | 112.1 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -93% | 0% | 11.8 | 10.4 | 13.1 | 1.1× | 6.0 | 112.1 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1373% | 0% | 13.0 | 11.6 | 15.1 | 1.2× | 6.8 | 112.1 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1526% | 100% | 10.3 | 9.0 | 11.2 | 0.9× | 4.4 | 112.1 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 2.4 | 2.1 | 2.8 | — | 2.2 | 112.6 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 10.0 | 8.7 | 11.6 | 4.1× | 4.6 | 112.6 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 9.9 | 8.8 | 11.2 | 4.0× | 4.5 | 112.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 18.6 | 13.9 | 19.4 | — | 27.8 | 112.6 |
| rtk git diff | 4 | 7,929 | 7,933 | +643% | 100% files named | 33.9 | 32.2 | 36.6 | 1.8× | 28.6 | 112.6 |
| rtk git status ¹ | 4 | 702 | 706 | -34% | 100% files named | 33.0 | 30.4 | 34.5 | 1.8× | 28.9 | 112.6 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | -9% | 100% files named | 10.3 | 9.4 | 10.9 | 0.6× | 12.7 | 112.6 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 742 | 750 | base | 100% | 28.9 | 23.1 | 31.9 | — | 25.4 | 112.6 |
| rtk test | 7 | 127 | 134 | -82% | 14% | 30.1 | 26.2 | 35.4 | 1.0× | 23.0 | 112.6 |
| rtk err | 7 | 82,504 | 82,511 | +10901% | 57% | 39.1 | 32.5 | 41.0 | 1.4× | 34.9 | 112.6 |
| rtk summary | 7 | 121 | 128 | -83% | 57% | 195 | 184 | 200 | 6.7× | 188 | 112.6 |
| raw output | 4 | 108,039 | 108,043 | +14306% | 100% | 13.1 | 11.4 | 14.8 | 0.5× | 12.6 | 112.6 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 112 | 120 | base | 100% | 383 | 349 | 447 | — | 402 | 113.3 |
| rtk pytest | 3 | 189 | 192 | +60% | 100% | 395 | 374 | 424 | 1.0× | 394 | 113.3 |
| raw pytest | 4 | 388 | 392 | +227% | 100% | 412 | 373 | 430 | 1.1× | 404 | 113.3 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | base | 100% | 61.4 | 53.9 | 62.3 | — | 74.0 | 113.3 |
| rtk cargo test | 4 | 212 | 216 | +64% | 100% | 63.8 | 57.6 | 65.1 | 1.0× | 67.7 | 113.3 |
| raw cargo test | 2 | 2,994 | 2,996 | +2170% | 100% | 47.1 | 43.1 | 48.2 | 0.8× | 52.8 | 113.3 |

#### TypeScript: tsc on 40 files, 3 errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 112 | 121 | base | 100% | 870 | 802 | 888 | — | 1,630 | 249.6 |
| rtk tsc | 7 | 112 | 119 | -2% | 100% | 876 | 804 | 906 | 1.0× | 1,622 | 245.5 |
| raw tsc | 5 | 77 | 82 | -32% | 100% | 882 | 803 | 911 | 1.0× | 1,658 | 247.3 |

#### ESLint on 40 files, 2 errors and 1 warning

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 109 | 115 | base | 100% | 253 | 236 | 257 | — | 311 | 113.3 |
| rtk lint eslint | 5 | 109 | 114 | -1% | 100% | 239 | 216 | 251 | 0.9× | 287 | 113.3 |
| raw eslint | 2 | 121 | 123 | +7% | 100% | 216 | 203 | 230 | 0.9× | 281 | 113.3 |

#### Vitest: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 145 | 152 | base | 100% | 627 | 607 | 683 | — | 5,428 | 124.4 |
| rtk vitest ¹ | 5 | 40 | 45 | -70% | 0% | 679 | 606 | 701 | 1.1× | 5,645 | 129.9 |
| raw vitest | 3 | 709 | 712 | +368% | 100% | 609 | 568 | 662 | 1.0× | 5,419 | 125.9 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 153 | 159 | base | 100% | 1,219 | 984 | 1,296 | — | 18,977 | 113.3 |
| rtk npm test | 4 | 551 | 555 | +249% | 100% | 1,137 | 1,061 | 1,501 | 0.9× | 18,156 | 113.3 |
| rtk test npm test | 5 | 105 | 110 | -31% | 57% | 1,176 | 999 | 1,272 | 1.0× | 18,289 | 113.3 |
| rtk jest | 3 | 1,302 | 1,305 | +721% | 100% | 1,052 | 878 | 1,377 | 0.9× | 18,742 | 113.3 |
| raw npm test | 2 | 563 | 565 | +255% | 100% | 1,089 | 1,025 | 1,236 | 0.9× | 17,475 | 113.3 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both tools drive `chromium-bench`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 131 | 173 | base | 4/4 PNGs | 762 | 632 | 791 | — | 791 | 217.7 |
| agent-browser (12 calls) ¹ | 113 | 136 | 249 | +44% | 4/4 PNGs | 1,287 | 1,225 | 1,290 | 1.7× | 472 | 114.6 |
| agent-browser batch (1 call) | 119 | 136 | 255 | +47% | 4/4 PNGs | 890 | 861 | 898 | 1.2× | 44.5 | 114.6 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 386 | 370 | 407 | — | 571 | 212.0 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 447 | 384 | 448 | 1.2× | 21.4 | 114.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 754 | 717 | 889 | 2.0× | 240 | 114.6 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 547 | 535 | 663 | 1.4× | 40.3 | 114.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 138 | 137 | 142 | 0.4× | 38.6 | 114.6 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 339 | 316 | 344 | — | 519 | 212.4 |
| agent-browser (4 calls) | 32 | 154 | 186 | +11% | 100% | 653 | 630 | 653 | 1.9× | 157 | 114.6 |
| agent-browser batch (1 call) | 34 | 161 | 195 | +16% | 100% | 539 | 532 | 545 | 1.6× | 39.1 | 114.6 |

#### Accessibility tree of the whole page

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 445 | 434 | 452 | — | 614 | 215.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 834 | 769 | 848 | 1.9× | 161 | 114.6 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 740 | 724 | 749 | 1.7× | 43.0 | 114.6 |

#### Accessibility tree of one form

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 476 | 448 | 492 | — | 624 | 212.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 837 | 780 | 841 | 1.8× | 156 | 114.6 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 730 | 652 | 732 | 1.5× | 37.8 | 114.6 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 39.1 | 15.4 |
| console | 33.9 | 16.2 |
| screenshot #card | 67.0 | 60.7 |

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
