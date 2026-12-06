# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.3; commit: 372f59e; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 5.8 | 5.2 | 6.7 | — | 8.4 | 111.2 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 5.7 | 5.1 | 6.3 | 1.0× | 8.2 | 111.2 |
| rtk rg -n | 8 | 1,858 | 1,866 | +34% | 100% | 15.1 | 13.8 | 17.0 | 2.6× | 16.8 | 111.2 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +281% | 0% | 49.2 | 44.6 | 54.1 | 8.5× | 15.5 | 111.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +34% | 100% | 16.2 | 15.2 | 17.2 | 2.8× | 9.6 | 111.2 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +34% | 100% | 6.1 | 5.1 | 6.5 | 1.1× | 12.4 | 111.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | base | 100% | 7.3 | 6.3 | 8.6 | — | 7.3 | 111.2 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 7.2 | 6.4 | 8.4 | 1.0× | 7.2 | 111.2 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -12% | 22% | 10.0 | 9.3 | 11.5 | 1.4× | 4.9 | 111.2 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1441% | 0% | 10.0 | 9.0 | 10.8 | 1.4× | 4.8 | 111.2 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1613% | 100% | 9.4 | 8.0 | 10.0 | 1.3× | 3.8 | 111.2 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 1.7 | 1.5 | 2.1 | — | 1.5 | 111.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.5 | 7.3 | 8.9 | 5.1× | 3.6 | 111.2 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 8.3 | 7.2 | 8.6 | 4.9× | 3.5 | 111.2 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 5.3 | 4.0 | 6.0 | — | 6.0 | 111.2 |
| rtk git diff | 4 | 2,372 | 2,376 | +2483% | 100% files named | 13.7 | 13.1 | 15.0 | 2.6× | 6.2 | 111.2 |
| rtk git status ¹ | 4 | 90 | 94 | +2% | 100% files named | 13.3 | 12.4 | 14.5 | 2.5× | 5.8 | 111.2 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +57% | 100% files named | 2.7 | 2.3 | 3.1 | 0.5× | 2.4 | 111.2 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 134 | 142 | base | 100% | 11.4 | 11.0 | 12.5 | — | 10.9 | 111.2 |
| rtk test | 7 | 118 | 125 | -12% | 14% | 22.2 | 20.5 | 118 | 1.9× | 13.6 | 111.2 |
| rtk err | 7 | 4,507 | 4,514 | +3079% | 57% | 22.4 | 20.3 | 109 | 2.0× | 15.3 | 111.2 |
| rtk summary | 7 | 111 | 118 | -17% | 57% | 26.7 | 25.2 | 84.2 | 2.3× | 19.8 | 111.2 |
| raw output | 4 | 6,035 | 6,039 | +4153% | 100% | 8.1 | 7.4 | 8.8 | 0.7× | 7.9 | 111.2 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 11.9 | 10.7 | 12.7 | 1.1× | 53.7 | 113.2 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 10.6 | 9.9 | 11.5 | — | 53.4 | 113.2 |
| rtk rg -n | 8 | 4,720 | 4,728 | -83% | 12% | 41.5 | 39.6 | 43.9 | 3.9× | 92.9 | 113.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -81% | 0% | 121 | 108 | 127 | 11.3× | 91.7 | 113.2 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -83% | 12% | 80.4 | 75.4 | 82.9 | 7.6× | 69.9 | 113.2 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 100% | 19.7 | 15.2 | 21.3 | 1.9× | 81.2 | 113.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | base | 100% | 8.6 | 7.9 | 11.8 | — | 8.8 | 113.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 8.5 | 7.6 | 10.9 | 1.0× | 8.5 | 113.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -92% | 0% | 9.6 | 8.8 | 11.6 | 1.1× | 5.0 | 113.2 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1512% | 0% | 10.0 | 9.3 | 10.9 | 1.2× | 5.4 | 113.2 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1680% | 100% | 8.2 | 7.5 | 9.2 | 1.0× | 3.5 | 113.2 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 1.7 | 1.5 | 1.9 | — | 1.5 | 113.2 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 7.8 | 7.2 | 8.2 | 4.7× | 3.2 | 113.2 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 7.5 | 7.2 | 8.1 | 4.6× | 3.2 | 113.2 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 11.9 | 11.0 | 12.2 | — | 18.3 | 113.2 |
| rtk git diff | 4 | 7,929 | 7,933 | +1060% | 100% files named | 27.7 | 26.6 | 29.6 | 2.3× | 22.4 | 113.2 |
| rtk git status ¹ | 4 | 702 | 706 | +3% | 100% files named | 25.9 | 24.2 | 26.9 | 2.2× | 20.4 | 113.2 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | +42% | 100% files named | 8.5 | 7.9 | 9.6 | 0.7× | 7.8 | 113.2 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | base | 100% | 15.3 | 13.9 | 16.6 | — | 15.0 | 113.2 |
| rtk test | 7 | 127 | 134 | -12% | 14% | 24.6 | 22.9 | 28.0 | 1.6× | 18.6 | 113.2 |
| rtk err | 7 | 82,504 | 82,511 | +54184% | 57% | 30.7 | 27.9 | 33.3 | 2.0× | 27.5 | 113.2 |
| rtk summary | 7 | 121 | 128 | -16% | 57% | 176 | 161 | 196 | 11.5× | 171 | 113.2 |
| raw output | 4 | 108,039 | 108,043 | +70981% | 100% | 10.5 | 9.4 | 11.7 | 0.7× | 10.3 | 113.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 113 | 121 | base | 100% | 268 | 259 | 296 | — | 278 | 113.7 |
| rtk pytest | 3 | 191 | 194 | +60% | 100% | 297 | 281 | 302 | 1.1× | 289 | 113.7 |
| raw pytest | 4 | 388 | 392 | +224% | 100% | 286 | 268 | 300 | 1.1× | 288 | 113.7 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 126 | 132 | base | 100% | 36.9 | 34.9 | 38.6 | — | 48.9 | 113.7 |
| rtk cargo test | 4 | 213 | 217 | +64% | 100% | 50.6 | 49.2 | 51.5 | 1.4× | 52.6 | 113.7 |
| raw cargo test | 2 | 2,994 | 2,996 | +2170% | 100% | 37.1 | 34.9 | 37.7 | 1.0× | 36.3 | 113.7 |

#### TypeScript: tsc on 40 files, 3 errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | base | 100% | 659 | 637 | 669 | — | 1,261 | 247.5 |
| rtk tsc | 7 | 112 | 119 | +47% | 100% | 670 | 643 | 689 | 1.0× | 1,252 | 247.8 |
| raw tsc | 5 | 77 | 82 | +1% | 100% | 636 | 622 | 675 | 1.0× | 1,223 | 244.2 |

#### ESLint on 40 files, 2 errors and 1 warning

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | base | 100% | 159 | 153 | 162 | — | 200 | 113.7 |
| rtk lint eslint | 5 | 114 | 119 | +40% | 100% | 163 | 155 | 173 | 1.0× | 197 | 113.7 |
| raw eslint | 2 | 121 | 123 | +45% | 100% | 160 | 150 | 160 | 1.0× | 198 | 113.7 |

#### Vitest: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 145 | 152 | base | 100% | 446 | 443 | 458 | — | 3,695 | 130.0 |
| rtk vitest ¹ | 5 | 40 | 45 | -70% | 0% | 471 | 451 | 491 | 1.1× | 3,754 | 129.2 |
| raw vitest | 3 | 709 | 712 | +368% | 100% | 454 | 445 | 465 | 1.0× | 3,682 | 131.3 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 153 | 159 | base | 100% | 795 | 754 | 805 | — | 12,083 | 113.7 |
| rtk npm test | 4 | 551 | 555 | +249% | 100% | 776 | 757 | 795 | 1.0× | 12,140 | 113.7 |
| rtk test npm test | 5 | 104 | 109 | -31% | 57% | 780 | 733 | 823 | 1.0× | 12,082 | 113.7 |
| rtk jest | 3 | 1,305 | 1,308 | +723% | 100% | 702 | 683 | 708 | 0.9× | 12,139 | 113.7 |
| raw npm test | 2 | 563 | 565 | +255% | 100% | 780 | 759 | 844 | 1.0× | 12,699 | 113.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

5 timed runs after 1 warmup; both tools drive `chromium-bench`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 131 | 173 | base | 4/4 PNGs | 458 | 450 | 469 | — | 1,450 | 219.2 |
| agent-browser (12 calls) ¹ | 113 | 136 | 249 | +44% | 4/4 PNGs | 998 | 960 | 1,008 | 2.2× | 2,060 | 219.5 |
| agent-browser batch (1 call) | 119 | 136 | 255 | +47% | 4/4 PNGs | 633 | 615 | 634 | 1.4× | 1,485 | 216.7 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 336 | 331 | 345 | — | 1,048 | 213.9 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 360 | 355 | 368 | 1.1× | 1,190 | 213.9 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 646 | 637 | 648 | 1.9× | 1,615 | 219.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 505 | 497 | 506 | 1.5× | 1,127 | 214.2 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 134 | 133 | 135 | 0.4× | 41.6 | 114.8 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 331 | 276 | 335 | — | 982 | 213.6 |
| agent-browser (4 calls) | 32 | 156 | 188 | +12% | 100% | 595 | 581 | 597 | 1.8× | 1,508 | 214.6 |
| agent-browser batch (1 call) | 34 | 158 | 192 | +14% | 100% | 496 | 484 | 497 | 1.5× | 1,167 | 214.2 |

#### Accessibility tree of the whole page

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 347 | 293 | 351 | — | 1,072 | 214.1 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 599 | 594 | 605 | 1.7× | 1,498 | 214.8 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 519 | 501 | 520 | 1.5× | 1,250 | 214.1 |

#### Accessibility tree of one form

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 428 | 348 | 454 | — | 1,244 | 214.8 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 755 | 599 | 773 | 1.8× | 1,591 | 219.7 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 630 | 499 | 647 | 1.5× | 1,356 | 215.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 30.3 | 12.6 |
| console | 29.7 | 13.7 |
| screenshot #card | 64.4 | 60.6 |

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
