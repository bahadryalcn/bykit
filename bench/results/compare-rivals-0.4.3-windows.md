# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.3; commit: 79a1540; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: msedge.exe 158.0.4370.61
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 18.2 | 17.1 | 19.4 | — | 45.8 | 3.6 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 18.9 | 17.0 | 20.7 | 1.0× | 31.2 | 3.8 |
| rtk rg -n | 8 | 2,026 | 2,034 | +46% | 100% | 40.6 | 37.2 | 45.2 | 2.2× | 30.2 | 3.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +281% | 0% | 125 | 116 | 128 | 6.9× | 102 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +34% | 100% | 103 | 97.6 | 108 | 5.6× | 86.5 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +46% | 100% | 17.8 | 15.8 | 19.8 | 1.0× | 58.3 | 3.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | base | 100% | 17.0 | 15.8 | 19.7 | — | 9.4 | 4.7 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 17.2 | 15.7 | 19.2 | 1.0× | 12.5 | 4.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -12% | 22% | 23.3 | 21.4 | 25.1 | 1.4× | 21.9 | 2.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1441% | 0% | 22.7 | 21.6 | 25.9 | 1.3× | 15.6 | 2.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1613% | 100% | 22.7 | 21.0 | 25.9 | 1.3× | 17.7 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 9.8 | 9.0 | 11.1 | — | 7.3 | 1.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 22.1 | 20.2 | 23.7 | 2.3× | 17.7 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 22.1 | 20.7 | 23.6 | 2.3× | 15.6 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 55.2 | 52.7 | 71.1 | — | 96.9 | 3.9 |
| rtk git diff | 4 | 2,372 | 2,376 | +2483% | 100% files named | 101 | 95.6 | 112 | 1.8× | 92.7 | 3.2 |
| rtk git status ¹ | 4 | 90 | 94 | +2% | 100% files named | 79.5 | 75.8 | 90.2 | 1.4× | 76.0 | 3.9 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +57% | 100% files named | 37.9 | 35.3 | 47.7 | 0.7× | 38.5 | 2.2 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | base | 100% | 49.9 | 48.0 | 56.3 | — | 42.7 | 5.8 |
| rtk test | 7 | 118 | 125 | -17% | 14% | 64.9 | 60.8 | 76.7 | 1.3× | 56.2 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | +2889% | 57% | 65.1 | 62.4 | 75.8 | 1.3× | 57.3 | 5.8 |
| rtk summary | 7 | 121 | 128 | -15% | 57% | 99.1 | 93.9 | 105 | 2.0× | 85.4 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | +3900% | 100% | 33.9 | 32.5 | 37.6 | 0.7× | 22.9 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 55.1 | 50.9 | 72.0 | 1.1× | 467 | 5.5 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 52.4 | 49.7 | 56.2 | — | 418 | 5.5 |
| rtk rg -n | 8 | 5,054 | 5,062 | -82% | 12% | 85.3 | 79.9 | 92.5 | 1.6× | 438 | 3.9 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -81% | 0% | 999 | 923 | 1,130 | 19.1× | 947 | 8.8 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -83% | 12% | 839 | 820 | 1,011 | 16.0× | 873 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 100% | 52.8 | 48.9 | 58.6 | 1.0× | 415 | 4.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | base | 100% | 19.3 | 18.1 | 21.1 | — | 15.6 | 4.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 19.2 | 18.0 | 20.3 | 1.0× | 16.7 | 5.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -92% | 0% | 31.7 | 30.0 | 33.6 | 1.6× | 19.8 | 3.3 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1512% | 0% | 32.1 | 30.2 | 35.2 | 1.7× | 18.8 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1680% | 100% | 30.1 | 28.0 | 34.0 | 1.6× | 18.8 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 10.1 | 8.8 | 11.7 | — | 7.3 | 1.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 31.3 | 28.4 | 43.2 | 3.1× | 19.8 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 30.0 | 29.0 | 33.6 | 3.0× | 13.5 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 75.0 | 70.9 | 79.1 | — | 146 | 13.6 |
| rtk git diff | 4 | 7,929 | 7,933 | +1060% | 100% files named | 149 | 146 | 157 | 2.0× | 192 | 13.0 |
| rtk git status ¹ | 4 | 702 | 706 | +3% | 100% files named | 92.8 | 89.0 | 102 | 1.2× | 133 | 12.7 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | +42% | 100% files named | 55.6 | 53.1 | 57.4 | 0.7× | 72.9 | 12.6 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | base | 100% | 55.7 | 52.0 | 61.9 | — | 44.8 | 5.8 |
| rtk test | 7 | 127 | 134 | -17% | 14% | 91.4 | 85.2 | 96.2 | 1.6× | 58.3 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | +51149% | 57% | 94.9 | 89.4 | 104 | 1.7× | 62.5 | 5.8 |
| rtk summary | 7 | 131 | 138 | -14% | 57% | 389 | 367 | 437 | 7.0× | 377 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | +67008% | 100% | 36.3 | 34.0 | 38.2 | 0.7× | 31.2 | 5.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | base | 100% | 1,176 | 1,063 | 1,219 | — | 1,007 | 45.9 |
| rtk pytest | 3 | 191 | 194 | +48% | 100% | 1,199 | 1,118 | 1,219 | 1.0× | 998 | 46.2 |
| raw pytest | 4 | 449 | 453 | +246% | 100% | 1,086 | 1,068 | 1,246 | 0.9× | 962 | 46.0 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 135 | 141 | base | 100% | 117 | 99.2 | 122 | — | 114 | 3.2 |
| rtk cargo test | 4 | 218 | 222 | +57% | 100% | 155 | 135 | 164 | 1.3× | 154 | 4.2 |
| raw cargo test | 2 | 2,998 | 3,000 | +2028% | 100% | 97.4 | 79.4 | 103 | 0.8× | 93.8 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows 11, bare metal**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 72 | 81 | base | 100% | 662 | 630 | 741 | — | 1,391 | 229.6 |
| rtk tsc | 7 | 112 | 119 | +47% | 100% | 678 | 663 | 728 | 1.0× | 1,478 | 229.2 |
| raw tsc | 5 | 80 | 85 | +5% | 100% | 658 | 619 | 675 | 1.0× | 1,357 | 228.6 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | base | 100% | 283 | 268 | 286 | — | 335 | 87.4 |
| rtk lint eslint | 5 | 110 | 115 | +31% | 100% | 324 | 311 | 327 | 1.1× | 306 | 87.7 |
| raw eslint | 2 | 166 | 168 | +91% | 100% | 263 | 259 | 283 | 0.9× | 328 | 87.1 |

#### Vitest: 30 test files, 3 failing

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | base | 100% | 750 | 725 | 767 | — | 5,754 | 139.5 |
| rtk vitest ¹ | 5 | 52 | 57 | -65% | 0% | 806 | 761 | 814 | 1.1× | 5,808 | 139.6 |
| raw vitest | 3 | 721 | 724 | +350% | 100% | 726 | 698 | 775 | 1.0× | 5,562 | 140.3 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows 11, bare metal**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 162 | 168 | base | 100% | 1,664 | 1,592 | 1,784 | — | 18,623 | 118.7 |
| rtk npm test | 4 | 546 | 550 | +227% | 100% | 1,718 | 1,643 | 1,733 | 1.0× | 18,681 | 118.2 |
| rtk test npm test | 5 | 106 | 111 | -34% | 57% | 1,732 | 1,672 | 1,756 | 1.0× | 18,344 | 118.4 |
| rtk jest | 3 | 1,705 | 1,708 | +917% | 100% | 1,402 | 1,329 | 1,478 | 0.8× | 18,170 | 118.1 |
| raw npm test | 2 | 558 | 560 | +233% | 100% | 1,654 | 1,572 | 1,722 | 1.0× | 18,748 | 118.4 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows 11, bare metal**

5 timed runs after 1 warmup; both tools drive `msedge.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 143 | 185 | base | 4/4 PNGs | 1,099 | 1,044 | 1,118 | — | 3,644 | 135.4 |
| agent-browser (12 calls) ¹ | 113 | 184 | 297 | +61% | 4/4 PNGs | 1,392 | 1,314 | 1,402 | 1.3× | 4,250 | 155.0 |
| agent-browser batch (1 call) | 119 | 184 | 303 | +64% | 4/4 PNGs | 1,300 | 1,174 | 1,319 | 1.2× | 3,934 | 154.9 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 962 | 892 | 993 | — | 3,453 | 128.2 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 1,186 | 1,148 | 1,205 | 1.2× | 3,522 | 125.1 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 1,287 | 1,210 | 1,314 | 1.3× | 3,916 | 134.3 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 1,172 | 1,085 | 1,207 | 1.2× | 3,800 | 132.3 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 135 | 134 | 136 | 0.1× | 68.8 | 3.5 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 928 | 903 | 950 | — | 3,653 | 166.4 |
| agent-browser (4 calls) | 32 | 155 | 187 | +11% | 100% | 1,198 | 1,142 | 1,212 | 1.3× | 4,122 | 154.5 |
| agent-browser batch (1 call) | 34 | 158 | 192 | +14% | 100% | 1,181 | 1,023 | 1,214 | 1.3× | 3,894 | 154.9 |

#### Accessibility tree of the whole page

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 956 | 949 | 993 | — | 3,641 | 166.2 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 1,225 | 1,188 | 1,254 | 1.3× | 4,019 | 154.3 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 1,140 | 1,114 | 1,190 | 1.2× | 4,212 | 153.1 |

#### Accessibility tree of one form

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 971 | 856 | 991 | — | 3,681 | 168.3 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 1,288 | 1,127 | 1,293 | 1.3× | 4,022 | 153.7 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 1,211 | 1,046 | 1,256 | 1.2× | 3,650 | 154.6 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows 11, bare metal**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 20.6 | 24.1 |
| console | 18.7 | 25.6 |
| screenshot #card | 41.6 | 48.8 |

#### Tasks only one side has a command for

**Windows 11, bare metal**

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
