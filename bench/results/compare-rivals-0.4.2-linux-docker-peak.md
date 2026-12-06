# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; bykit: bykit 0.4.2; commit: f55b230; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; process accounting: wait4 and sampled descendants; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- tokens: tiktoken o200k_base; CLI rows: median of 5 runs after 1 warmups, arms interleaved; browser rows: 3 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 6.4 | 5.8 | 7.1 | — | 9.4 | 7.8 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 6.6 | 6.0 | 6.6 | 1.0× | 8.5 | 7.7 |
| rtk rg -n | 8 | 1,858 | 1,866 | +34% | 100% | 14.9 | 13.9 | 15.2 | 2.3× | 13.8 | 10.4 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +281% | 0% | 45.3 | 43.4 | 46.8 | 7.1× | 11.8 | 11.3 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +34% | 100% | 15.0 | 14.9 | 15.6 | 2.4× | 7.0 | 10.5 |
| rg -n (no wrapper) | 6 | 1,858 | 1,864 | +34% | 100% | 6.8 | 6.3 | 6.8 | 1.1× | 10.2 | 4.8 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | base | 100% | 6.9 | 6.7 | 6.9 | — | 4.0 | 10.1 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 6.7 | 6.4 | 6.8 | 1.0× | 4.5 | 10.1 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -12% | 22% | 9.2 | 9.0 | 9.4 | 1.3× | 3.7 | 10.2 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1441% | 0% | 9.3 | 8.8 | 9.5 | 1.4× | 3.5 | 10.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1613% | 100% | 8.3 | 7.9 | 8.3 | 1.2× | 2.8 | 8.9 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 2.3 | 2.2 | 2.7 | — | 0.9 | 6.5 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.4 | 8.2 | 8.9 | 3.7× | 3.0 | 9.5 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 8.2 | 8.2 | 8.2 | 3.6× | 2.9 | 9.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 6.0 | 4.9 | 6.0 | — | 5.7 | 6.6 |
| rtk git diff | 4 | 2,372 | 2,376 | +2483% | 100% files named | 14.1 | 13.8 | 14.2 | 2.3× | 5.7 | 10.3 |
| rtk git status ¹ | 4 | 90 | 94 | +2% | 100% files named | 13.7 | 13.5 | 13.8 | 2.3× | 5.2 | 9.3 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +57% | 100% files named | 3.4 | 3.2 | 4.2 | 0.6× | 1.9 | 4.7 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 133 | 141 | base | 100% | 13.5 | 12.4 | 13.5 | — | 10.9 | 8.3 |
| rtk test | 7 | 118 | 125 | -11% | 14% | 21.3 | 20.1 | 23.2 | 1.6× | 14.3 | 11.0 |
| rtk err | 7 | 4,507 | 4,514 | +3101% | 57% | 21.0 | 20.0 | 21.5 | 1.6× | 14.9 | 11.2 |
| rtk summary | 7 | 111 | 118 | -16% | 57% | 26.2 | 24.8 | 26.6 | 1.9× | 18.9 | 10.6 |
| raw output | 4 | 6,035 | 6,039 | +4183% | 100% | 9.1 | 9.0 | 9.6 | 0.7× | 6.5 | 8.0 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 13.4 | 12.7 | 13.6 | 1.1× | 51.6 | 8.8 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 12.0 | 11.3 | 12.4 | — | 49.8 | 8.8 |
| rtk rg -n | 8 | 4,720 | 4,728 | -83% | 12% | 40.9 | 40.4 | 41.6 | 3.4× | 93.0 | 11.9 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -81% | 0% | 118 | 115 | 118 | 9.8× | 88.2 | 17.5 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -83% | 12% | 79.6 | 73.7 | 79.9 | 6.6× | 68.1 | 11.9 |
| rg -n (no wrapper) | 6 | 38,270 | 38,276 | +35% | 100% | 18.0 | 16.6 | 19.1 | 1.5× | 76.6 | 5.5 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | base | 100% | 8.6 | 8.3 | 9.2 | — | 5.1 | 9.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 9.9 | 8.3 | 10.4 | 1.2× | 6.3 | 10.2 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -92% | 0% | 9.2 | 8.9 | 9.5 | 1.1× | 4.1 | 10.9 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1512% | 0% | 10.4 | 9.3 | 10.6 | 1.2× | 4.8 | 11.7 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1680% | 100% | 8.7 | 8.3 | 9.1 | 1.0× | 3.3 | 9.4 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 2.5 | 2.2 | 2.6 | — | 1.1 | 6.7 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 8.6 | 8.0 | 8.8 | 3.4× | 3.3 | 9.4 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 8.2 | 7.7 | 8.4 | 3.3× | 2.9 | 9.3 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 11.7 | 11.7 | 11.9 | — | 18.9 | 6.5 |
| rtk git diff | 4 | 7,929 | 7,933 | +1060% | 100% files named | 27.1 | 26.0 | 27.5 | 2.3× | 16.3 | 10.3 |
| rtk git status ¹ | 4 | 702 | 706 | +3% | 100% files named | 25.1 | 24.8 | 25.9 | 2.1× | 19.0 | 9.3 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | +42% | 100% files named | 9.8 | 8.7 | 10.0 | 0.8× | 6.5 | 5.5 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 144 | 152 | base | 100% | 14.6 | 14.2 | 17.0 | — | 12.7 | 8.4 |
| rtk test | 7 | 127 | 134 | -12% | 14% | 23.8 | 23.3 | 24.3 | 1.6× | 18.0 | 12.1 |
| rtk err | 7 | 82,504 | 82,511 | +54184% | 57% | 28.8 | 28.3 | 30.9 | 2.0× | 25.8 | 12.8 |
| rtk summary | 7 | 121 | 128 | -16% | 57% | 160 | 157 | 166 | 10.9× | 154 | 12.0 |
| raw output | 4 | 108,039 | 108,043 | +70981% | 100% | 10.6 | 9.9 | 10.6 | 0.7× | 8.3 | 8.1 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 112 | 120 | base | 100% | 253 | 245 | 255 | — | 250 | 37.0 |
| rtk pytest | 3 | 190 | 193 | +61% | 100% | 271 | 268 | 274 | 1.1× | 268 | 36.2 |
| raw pytest | 4 | 388 | 392 | +227% | 100% | 264 | 259 | 267 | 1.0× | 265 | 37.0 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 128 | 134 | base | 100% | 36.0 | 34.8 | 36.7 | — | 33.3 | 18.4 |
| rtk cargo test | 4 | 213 | 217 | +62% | 100% | 53.4 | 49.9 | 53.8 | 1.5× | 54.7 | 18.2 |
| raw cargo test | 2 | 2,994 | 2,996 | +2136% | 100% | 37.7 | 36.8 | 37.8 | 1.0× | 36.0 | 18.3 |

#### TypeScript: tsc on 40 files, 3 errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 83 | 92 | base | 100% | 631 | 618 | 637 | — | 1,227 | 242.7 |
| rtk tsc | 7 | 112 | 119 | +29% | 100% | 657 | 639 | 659 | 1.0× | 1,240 | 247.3 |
| raw tsc | 5 | 77 | 82 | -11% | 100% | 640 | 627 | 644 | 1.0× | 1,235 | 246.5 |

#### ESLint on 40 files, 2 errors and 1 warning

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 79 | 85 | base | 100% | 147 | 144 | 151 | — | 186 | 86.1 |
| rtk lint eslint | 5 | 108 | 113 | +33% | 100% | 155 | 155 | 156 | 1.1× | 186 | 86.5 |
| raw eslint | 2 | 121 | 123 | +45% | 100% | 143 | 136 | 148 | 1.0× | 188 | 86.7 |

#### Vitest: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 145 | 152 | base | 100% | 469 | 443 | 492 | — | 3,883 | 128.6 |
| rtk vitest ¹ | 5 | 41 | 46 | -70% | 0% | 464 | 449 | 470 | 1.0× | 3,695 | 130.4 |
| raw vitest | 3 | 710 | 713 | +369% | 100% | 458 | 437 | 466 | 1.0× | 3,794 | 129.1 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 153 | 159 | base | 100% | 735 | 715 | 743 | — | 11,266 | 97.7 |
| rtk npm test | 4 | 551 | 555 | +249% | 100% | 764 | 709 | 768 | 1.0× | 11,122 | 97.8 |
| rtk test npm test | 5 | 104 | 109 | -31% | 57% | 762 | 711 | 777 | 1.0× | 11,210 | 97.5 |
| rtk jest | 3 | 1,303 | 1,306 | +721% | 100% | 656 | 638 | 667 | 0.9× | 10,897 | 97.2 |
| raw npm test | 2 | 563 | 565 | +255% | 100% | 722 | 680 | 728 | 1.0× | 11,065 | 97.8 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

3 timed runs after 1 warmup; both tools drive `chromium-bench`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 131 | 173 | base | 4/4 PNGs | 475 | 456 | 611 | — | 1,517 | 219.6 |
| agent-browser (12 calls) ¹ | 113 | 136 | 249 | +44% | 4/4 PNGs | 980 | 966 | 999 | 2.1× | 2,135 | 219.8 |
| agent-browser batch (1 call) | 119 | 136 | 255 | +47% | 4/4 PNGs | 633 | 624 | 635 | 1.3× | 1,471 | 216.4 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 332 | 306 | 343 | — | 1,020 | 215.0 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 357 | 350 | 357 | 1.1× | 1,159 | 213.6 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 656 | 645 | 665 | 2.0× | 1,634 | 219.1 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 501 | 489 | 502 | 1.5× | 1,090 | 214.2 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 132 | 131 | 136 | 0.4× | 38.2 | 51.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 306 | 286 | 330 | — | 967 | 213.7 |
| agent-browser (4 calls) | 32 | 155 | 187 | +11% | 100% | 591 | 578 | 596 | 1.9× | 1,422 | 214.4 |
| agent-browser batch (1 call) | 34 | 155 | 189 | +12% | 100% | 491 | 454 | 496 | 1.6× | 1,096 | 215.3 |

#### Accessibility tree of the whole page

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 333 | 294 | 333 | — | 960 | 213.5 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 585 | 547 | 602 | 1.8× | 1,452 | 215.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 504 | 502 | 505 | 1.5× | 1,120 | 214.4 |

#### Accessibility tree of one form

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 352 | 349 | 785 | — | 1,157 | 214.6 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 600 | 597 | 614 | 1.7× | 1,477 | 215.1 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 551 | 518 | 882 | 1.6× | 1,257 | 214.9 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 32.0 | 13.6 |
| console | 31.0 | 15.1 |
| screenshot #card | 65.8 | 50.5 |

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
