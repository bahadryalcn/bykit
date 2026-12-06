# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.2; commit: f55b230; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 5.9 | 4.9 | 6.7 | — | 9.2 | 111.3 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 5.8 | 4.7 | 6.3 | 1.0× | 7.9 | 111.3 |
| rtk rg -n | 8 | 1,858 | 1,866 | +34% | 100% | 27.1 | 26.0 | 29.4 | 4.6× | 16.0 | 111.3 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +281% | 0% | 138 | 131 | 153 | 23.4× | 22.7 | 111.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +34% | 100% | 28.2 | 26.2 | 31.0 | 4.8× | 9.7 | 111.3 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +34% | 100% | 6.3 | 4.8 | 7.2 | 1.1× | 11.3 | 111.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | base | 100% | 7.1 | 6.4 | 8.1 | — | 7.0 | 111.3 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 7.0 | 6.0 | 7.9 | 1.0× | 6.7 | 111.3 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -12% | 22% | 23.3 | 21.6 | 25.4 | 3.3× | 4.9 | 111.3 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1441% | 0% | 23.1 | 22.2 | 24.3 | 3.2× | 4.9 | 111.3 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1613% | 100% | 22.2 | 21.2 | 23.7 | 3.1× | 4.0 | 111.3 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 1.9 | 1.5 | 2.4 | — | 1.7 | 111.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 20.4 | 19.0 | 25.8 | 10.7× | 3.7 | 111.3 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 21.4 | 19.5 | 23.7 | 11.2× | 3.9 | 111.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 5.5 | 5.2 | 5.9 | — | 6.5 | 111.3 |
| rtk git diff | 4 | 2,372 | 2,376 | +2483% | 100% files named | 25.8 | 24.2 | 28.1 | 4.7× | 6.5 | 111.3 |
| rtk git status ¹ | 4 | 90 | 94 | +2% | 100% files named | 25.3 | 23.7 | 26.6 | 4.6× | 5.7 | 111.3 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +57% | 100% files named | 2.9 | 2.3 | 3.5 | 0.5× | 2.7 | 111.3 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 132 | 140 | base | 100% | 11.9 | 11.0 | 13.3 | — | 11.5 | 111.3 |
| rtk test | 7 | 118 | 125 | -11% | 14% | 41.2 | 38.7 | 44.1 | 3.5× | 15.3 | 111.3 |
| rtk err | 7 | 4,507 | 4,514 | +3124% | 57% | 41.8 | 38.2 | 55.3 | 3.5× | 17.6 | 111.3 |
| rtk summary | 7 | 111 | 118 | -16% | 57% | 38.7 | 35.6 | 40.9 | 3.3× | 20.7 | 111.3 |
| raw output | 4 | 6,035 | 6,039 | +4214% | 100% | 8.7 | 6.9 | 9.6 | 0.7× | 8.3 | 111.3 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 12.3 | 11.3 | 13.1 | 1.1× | 58.9 | 113.3 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 11.0 | 9.6 | 12.1 | — | 55.2 | 113.3 |
| rtk rg -n | 8 | 4,720 | 4,728 | -83% | 12% | 62.4 | 59.8 | 64.5 | 5.7× | 95.8 | 113.3 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -81% | 0% | 221 | 203 | 235 | 20.2× | 102 | 113.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -83% | 12% | 106 | 95.2 | 111 | 9.6× | 74.7 | 113.3 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 100% | 16.5 | 13.7 | 19.1 | 1.5× | 75.9 | 113.3 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | base | 100% | 8.8 | 7.6 | 10.6 | — | 8.8 | 113.3 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 8.5 | 7.5 | 10.7 | 1.0× | 8.5 | 113.3 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -92% | 0% | 21.7 | 20.1 | 23.0 | 2.5× | 4.9 | 113.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1512% | 0% | 22.9 | 20.4 | 26.1 | 2.6× | 5.5 | 113.3 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1680% | 100% | 21.1 | 19.8 | 22.5 | 2.4× | 4.0 | 113.3 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 1.9 | 1.4 | 2.2 | — | 1.6 | 113.8 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 20.0 | 19.1 | 21.6 | 10.5× | 3.5 | 113.8 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 19.8 | 19.1 | 22.4 | 10.4× | 3.6 | 113.8 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 12.2 | 10.6 | 13.9 | — | 17.4 | 113.8 |
| rtk git diff | 4 | 7,929 | 7,933 | +1060% | 100% files named | 39.7 | 37.7 | 44.1 | 3.2× | 22.2 | 113.8 |
| rtk git status ¹ | 4 | 702 | 706 | +3% | 100% files named | 38.1 | 34.5 | 39.9 | 3.1× | 17.8 | 113.8 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | +42% | 100% files named | 8.5 | 7.7 | 11.1 | 0.7× | 10.0 | 113.8 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 142 | 150 | base | 100% | 16.6 | 13.7 | 18.9 | — | 15.8 | 114.3 |
| rtk test | 7 | 127 | 134 | -11% | 14% | 48.1 | 43.4 | 55.4 | 2.9× | 20.8 | 114.3 |
| rtk err | 7 | 82,504 | 82,511 | +54907% | 57% | 52.6 | 48.5 | 57.9 | 3.2× | 29.3 | 114.3 |
| rtk summary | 7 | 121 | 128 | -15% | 57% | 194 | 176 | 221 | 11.7× | 177 | 114.3 |
| raw output | 4 | 108,039 | 108,043 | +71929% | 100% | 11.8 | 9.2 | 13.4 | 0.7× | 11.3 | 114.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 112 | 120 | base | 100% | 274 | 256 | 294 | — | 277 | 114.6 |
| rtk pytest | 3 | 192 | 195 | +62% | 100% | 312 | 302 | 319 | 1.1× | 287 | 114.6 |
| raw pytest | 4 | 390 | 394 | +228% | 100% | 294 | 277 | 299 | 1.1× | 292 | 114.6 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | base | 100% | 36.4 | 35.8 | 38.1 | — | 44.9 | 114.6 |
| rtk cargo test | 4 | 211 | 215 | +63% | 100% | 70.3 | 65.6 | 71.0 | 1.9× | 52.3 | 114.6 |
| raw cargo test | 2 | 2,994 | 2,996 | +2170% | 100% | 34.5 | 32.5 | 38.2 | 1.0× | 35.1 | 114.6 |

#### TypeScript: tsc on 40 files, 3 errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 83 | 92 | base | 100% | 652 | 628 | 660 | — | 1,255 | 244.6 |
| rtk tsc | 7 | 112 | 119 | +29% | 100% | 675 | 649 | 688 | 1.0× | 1,260 | 245.3 |
| raw tsc | 5 | 77 | 82 | -11% | 100% | 647 | 617 | 683 | 1.0× | 1,248 | 250.4 |

#### ESLint on 40 files, 2 errors and 1 warning

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | base | 100% | 168 | 150 | 170 | — | 206 | 114.6 |
| rtk lint eslint | 5 | 111 | 116 | +36% | 100% | 207 | 179 | 209 | 1.2× | 214 | 114.6 |
| raw eslint | 2 | 127 | 129 | +52% | 100% | 168 | 148 | 173 | 1.0× | 206 | 114.6 |

#### Vitest: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 144 | 151 | base | 100% | 473 | 437 | 476 | — | 3,751 | 132.6 |
| rtk vitest ¹ | 5 | 42 | 47 | -69% | 0% | 487 | 480 | 494 | 1.0× | 3,695 | 131.8 |
| raw vitest | 3 | 711 | 714 | +373% | 100% | 457 | 435 | 470 | 1.0× | 3,723 | 129.9 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 151 | 157 | base | 100% | 751 | 718 | 759 | — | 11,487 | 114.6 |
| rtk npm test | 4 | 551 | 555 | +254% | 100% | 780 | 735 | 810 | 1.0× | 11,497 | 114.6 |
| rtk test npm test | 5 | 105 | 110 | -30% | 57% | 759 | 741 | 789 | 1.0× | 11,341 | 114.6 |
| rtk jest | 3 | 1,309 | 1,312 | +736% | 100% | 673 | 660 | 694 | 0.9× | 11,116 | 114.6 |
| raw npm test | 2 | 563 | 565 | +260% | 100% | 723 | 697 | 737 | 1.0× | 11,011 | 114.6 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both tools drive `chromium-bench`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | base | 4/4 PNGs | 573 | 559 | 593 | — | 1,506 | 219.5 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | +47% | 4/4 PNGs | 1,117 | 1,078 | 1,124 | 1.9× | 2,079 | 220.6 |
| agent-browser batch (1 call) | 119 | 144 | 263 | +50% | 4/4 PNGs | 795 | 772 | 853 | 1.4× | 1,553 | 219.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 344 | 332 | 459 | — | 1,140 | 214.6 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 411 | 356 | 536 | 1.2× | 1,317 | 214.4 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 665 | 647 | 782 | 1.9× | 1,658 | 219.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 523 | 498 | 653 | 1.5× | 1,270 | 214.7 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 135 | 132 | 137 | 0.4× | 43.2 | 115.6 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 320 | 275 | 328 | — | 1,012 | 214.2 |
| agent-browser (4 calls) | 32 | 156 | 188 | +12% | 100% | 595 | 531 | 608 | 1.9× | 1,532 | 214.5 |
| agent-browser batch (1 call) | 34 | 158 | 192 | +14% | 100% | 498 | 492 | 500 | 1.6× | 1,080 | 214.4 |

#### Accessibility tree of the whole page

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 293 | 278 | 348 | — | 974 | 213.4 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 603 | 598 | 604 | 2.1× | 1,471 | 214.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 504 | 499 | 506 | 1.7× | 1,130 | 214.5 |

#### Accessibility tree of one form

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 346 | 298 | 452 | — | 1,126 | 215.2 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 635 | 592 | 731 | 1.8× | 1,604 | 215.8 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 627 | 501 | 637 | 1.8× | 1,338 | 214.5 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 29.3 | 11.9 |
| console | 29.1 | 13.4 |
| screenshot #card | 64.1 | 60.1 |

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
