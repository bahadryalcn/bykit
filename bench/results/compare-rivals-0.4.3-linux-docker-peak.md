# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.3; commit: 372f59e; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- tokens: tiktoken o200k_base; CLI rows: median of 5 runs after 1 warmups, arms interleaved; browser rows: 3 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 7.0 | 6.2 | 7.2 | — | 9.0 | 7.8 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 6.5 | 6.0 | 7.7 | 0.9× | 8.5 | 7.9 |
| rtk rg -n | 8 | 1,858 | 1,866 | +34% | 100% | 17.0 | 14.7 | 17.4 | 2.4× | 18.0 | 10.3 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +281% | 0% | 54.2 | 47.9 | 54.9 | 7.8× | 17.6 | 11.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +34% | 100% | 17.0 | 16.9 | 17.2 | 2.4× | 9.5 | 10.7 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +34% | 100% | 7.3 | 6.7 | 7.5 | 1.0× | 12.2 | 5.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | base | 100% | 7.2 | 6.9 | 8.0 | — | 4.2 | 9.7 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 7.2 | 6.9 | 7.3 | 1.0× | 4.7 | 9.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -12% | 22% | 10.5 | 9.9 | 10.7 | 1.5× | 4.4 | 10.2 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1441% | 0% | 10.0 | 9.8 | 10.0 | 1.4× | 4.2 | 10.5 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1613% | 100% | 9.4 | 9.0 | 10.4 | 1.3× | 3.5 | 8.8 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 2.5 | 2.4 | 2.6 | — | 0.6 | 6.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.7 | 8.5 | 9.1 | 3.4× | 3.3 | 9.5 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 9.3 | 8.8 | 9.4 | 3.7× | 3.6 | 9.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 6.3 | 5.6 | 6.4 | — | 6.6 | 6.7 |
| rtk git diff | 4 | 2,372 | 2,376 | +2483% | 100% files named | 14.5 | 13.7 | 15.1 | 2.3× | 5.7 | 10.0 |
| rtk git status ¹ | 4 | 90 | 94 | +2% | 100% files named | 13.9 | 13.6 | 14.6 | 2.2× | 4.9 | 9.4 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +57% | 100% files named | 4.3 | 3.3 | 4.5 | 0.7× | 1.8 | 4.7 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | base | 100% | 13.1 | 12.0 | 13.4 | — | 10.0 | 8.0 |
| rtk test | 7 | 118 | 125 | -11% | 14% | 23.9 | 21.9 | 24.2 | 1.8× | 14.5 | 10.7 |
| rtk err | 7 | 4,507 | 4,514 | +3101% | 57% | 22.3 | 22.0 | 22.5 | 1.7× | 15.6 | 11.1 |
| rtk summary | 7 | 111 | 118 | -16% | 57% | 28.0 | 26.3 | 28.4 | 2.1× | 18.6 | 10.7 |
| raw output | 4 | 6,035 | 6,039 | +4183% | 100% | 9.9 | 8.4 | 10.3 | 0.8× | 7.6 | 8.0 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 13.4 | 12.3 | 14.4 | 1.1× | 51.2 | 8.6 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 11.8 | 11.3 | 11.8 | — | 55.2 | 8.5 |
| rtk rg -n | 8 | 4,720 | 4,728 | -83% | 12% | 43.4 | 42.3 | 43.9 | 3.7× | 95.1 | 11.9 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -81% | 0% | 128 | 124 | 136 | 10.9× | 99.0 | 17.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -83% | 12% | 80.4 | 77.5 | 81.4 | 6.8× | 70.4 | 12.0 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 100% | 22.0 | 21.5 | 22.8 | 1.9× | 85.6 | 7.7 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | base | 100% | 10.1 | 8.9 | 10.7 | — | 7.8 | 10.2 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 10.4 | 9.4 | 10.4 | 1.0× | 6.8 | 9.8 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -92% | 0% | 10.9 | 9.8 | 10.9 | 1.1× | 5.2 | 10.8 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1512% | 0% | 11.6 | 10.9 | 12.3 | 1.1× | 6.0 | 11.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1680% | 100% | 10.0 | 9.3 | 10.6 | 1.0× | 4.3 | 9.0 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 2.5 | 2.4 | 2.6 | — | 0.8 | 6.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.8 | 8.7 | 9.0 | 3.6× | 3.7 | 9.5 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 8.6 | 8.5 | 9.0 | 3.5× | 3.3 | 9.4 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 13.9 | 12.9 | 14.0 | — | 18.5 | 6.6 |
| rtk git diff | 4 | 7,929 | 7,933 | +1060% | 100% files named | 29.1 | 28.3 | 32.8 | 2.1× | 22.9 | 10.4 |
| rtk git status ¹ | 4 | 702 | 706 | +3% | 100% files named | 26.1 | 25.6 | 27.0 | 1.9× | 21.0 | 9.2 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | +42% | 100% files named | 9.6 | 9.0 | 10.1 | 0.7× | 8.1 | 5.5 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | base | 100% | 15.0 | 14.7 | 17.1 | — | 13.1 | 8.3 |
| rtk test | 7 | 127 | 134 | -11% | 14% | 28.2 | 25.8 | 28.2 | 1.9× | 20.2 | 12.2 |
| rtk err | 7 | 82,504 | 82,511 | +54543% | 57% | 32.4 | 31.3 | 33.4 | 2.2× | 28.1 | 12.8 |
| rtk summary | 7 | 121 | 128 | -15% | 57% | 168 | 165 | 170 | 11.2× | 160 | 12.0 |
| raw output | 4 | 108,039 | 108,043 | +71452% | 100% | 11.7 | 10.4 | 11.7 | 0.8× | 8.6 | 8.2 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 113 | 121 | base | 100% | 269 | 255 | 278 | — | 271 | 37.1 |
| rtk pytest | 3 | 191 | 194 | +60% | 100% | 295 | 278 | 295 | 1.1× | 287 | 36.1 |
| raw pytest | 4 | 390 | 394 | +226% | 100% | 284 | 279 | 289 | 1.1× | 283 | 37.1 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 128 | 134 | base | 100% | 41.6 | 35.7 | 43.2 | — | 59.9 | 18.2 |
| rtk cargo test | 4 | 215 | 219 | +63% | 100% | 56.9 | 50.7 | 60.4 | 1.4× | 57.4 | 18.0 |
| raw cargo test | 2 | 2,994 | 2,996 | +2136% | 100% | 40.7 | 38.1 | 41.5 | 1.0× | 39.4 | 18.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | base | 100% | 658 | 647 | 662 | — | 1,235 | 248.7 |
| rtk tsc | 7 | 112 | 119 | +47% | 100% | 643 | 631 | 647 | 1.0× | 1,214 | 246.9 |
| raw tsc | 5 | 77 | 82 | +1% | 100% | 637 | 634 | 646 | 1.0× | 1,226 | 250.4 |

#### ESLint on 40 files, 2 errors and 1 warning

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | base | 100% | 162 | 148 | 164 | — | 199 | 86.6 |
| rtk lint eslint | 5 | 110 | 115 | +35% | 100% | 170 | 164 | 172 | 1.0× | 200 | 86.1 |
| raw eslint | 2 | 127 | 129 | +52% | 100% | 151 | 145 | 163 | 0.9× | 196 | 86.5 |

#### Vitest: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 145 | 152 | base | 100% | 478 | 456 | 480 | — | 3,758 | 130.0 |
| rtk vitest ¹ | 5 | 42 | 47 | -69% | 0% | 458 | 450 | 460 | 1.0× | 3,661 | 129.0 |
| raw vitest | 3 | 711 | 714 | +370% | 100% | 462 | 450 | 466 | 1.0× | 3,690 | 130.0 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 152 | 158 | base | 100% | 794 | 763 | 816 | — | 12,449 | 97.8 |
| rtk npm test | 4 | 551 | 555 | +251% | 100% | 778 | 767 | 786 | 1.0× | 12,143 | 97.5 |
| rtk test npm test | 5 | 105 | 110 | -30% | 57% | 803 | 734 | 805 | 1.0× | 11,852 | 97.7 |
| rtk jest | 3 | 1,310 | 1,313 | +731% | 100% | 706 | 673 | 724 | 0.9× | 12,057 | 97.5 |
| raw npm test | 2 | 563 | 565 | +258% | 100% | 780 | 747 | 783 | 1.0× | 12,602 | 97.5 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

3 timed runs after 1 warmup; both tools drive `chromium-bench`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 133 | 175 | base | 4/4 PNGs | 456 | 451 | 469 | — | 1,420 | 216.9 |
| agent-browser (12 calls) ¹ | 113 | 144 | 257 | +47% | 4/4 PNGs | 979 | 960 | 993 | 2.1× | 2,099 | 219.3 |
| agent-browser batch (1 call) | 119 | 144 | 263 | +50% | 4/4 PNGs | 627 | 622 | 638 | 1.4× | 1,499 | 220.0 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 336 | 332 | 355 | — | 1,027 | 213.8 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 360 | 357 | 361 | 1.1× | 1,186 | 217.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 658 | 658 | 672 | 2.0× | 1,685 | 219.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 502 | 497 | 506 | 1.5× | 1,139 | 214.0 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 134 | 133 | 135 | 0.4× | 39.2 | 51.6 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 340 | 295 | 366 | — | 1,053 | 213.9 |
| agent-browser (4 calls) | 32 | 158 | 190 | +13% | 100% | 608 | 593 | 627 | 1.8× | 1,600 | 219.2 |
| agent-browser batch (1 call) | 34 | 159 | 193 | +15% | 100% | 507 | 497 | 512 | 1.5× | 1,137 | 214.3 |

#### Accessibility tree of the whole page

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 332 | 290 | 337 | — | 1,017 | 213.7 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 598 | 595 | 604 | 1.8× | 1,480 | 215.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 507 | 505 | 509 | 1.5× | 1,143 | 214.5 |

#### Accessibility tree of one form

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 341 | 304 | 344 | — | 1,010 | 213.9 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 601 | 584 | 609 | 1.8× | 1,482 | 220.1 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 511 | 510 | 522 | 1.5× | 1,168 | 216.1 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 32.4 | 13.6 |
| console | 29.5 | 14.4 |
| screenshot #card | 66.6 | 50.7 |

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
