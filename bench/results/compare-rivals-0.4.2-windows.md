# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.2; commit: f55b230; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: msedge.exe 158.0.4370.61
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,389 | 1,395 | base | 100% | 17.0 | 14.1 | 18.7 | — | 51.0 | 3.5 |
| bykit find --all | 8 | 1,402 | 1,410 | +1% | 100% | 16.9 | 14.4 | 18.1 | 1.0× | 42.7 | 3.7 |
| rtk rg -n | 8 | 2,026 | 2,034 | +46% | 100% | 38.2 | 35.0 | 55.1 | 2.2× | 32.3 | 3.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +281% | 0% | 130 | 112 | 144 | 7.6× | 106 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +34% | 100% | 108 | 90.3 | 125 | 6.4× | 91.7 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +46% | 100% | 17.3 | 15.2 | 18.7 | 1.0× | 12.5 | 2.9 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 701 | 710 | base | 100% | 15.2 | 14.5 | 17.2 | — | 13.5 | 4.7 |
| bykit read --outline --all | 11 | 710 | 721 | +2% | 100% | 15.2 | 14.0 | 16.3 | 1.0× | 14.6 | 4.5 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -12% | 22% | 26.1 | 24.1 | 62.0 | 1.7× | 20.8 | 2.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1441% | 0% | 29.1 | 23.1 | 65.0 | 1.9× | 20.8 | 2.9 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1613% | 100% | 27.1 | 21.4 | 73.5 | 1.8× | 14.6 | 2.6 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 8.7 | 7.3 | 9.5 | — | 1.0 | 1.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 20.6 | 17.5 | 21.7 | 2.4× | 17.7 | 2.6 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 19.9 | 18.9 | 21.8 | 2.3× | 16.7 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 89 | 92 | base | 100% files named | 53.3 | 47.6 | 57.6 | — | 79.2 | 3.9 |
| rtk git diff | 4 | 2,372 | 2,376 | +2483% | 100% files named | 93.9 | 91.3 | 106 | 1.8× | 90.6 | 3.2 |
| rtk git status ¹ | 4 | 90 | 94 | +2% | 100% files named | 71.7 | 67.9 | 76.3 | 1.3× | 79.2 | 3.9 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +57% | 100% files named | 35.0 | 32.8 | 38.0 | 0.7× | 36.5 | 2.2 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 143 | 151 | base | 100% | 59.8 | 54.9 | 68.6 | — | 47.9 | 5.8 |
| rtk test | 7 | 118 | 125 | -17% | 14% | 61.9 | 58.7 | 64.7 | 1.0× | 45.8 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | +2889% | 57% | 61.3 | 57.2 | 66.6 | 1.0× | 53.1 | 5.8 |
| rtk summary | 7 | 121 | 128 | -15% | 57% | 99.5 | 94.8 | 109 | 1.7× | 95.8 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | +3900% | 100% | 34.8 | 30.1 | 36.4 | 0.6× | 21.9 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,166 | 1,172 | -96% | 4% | 50.5 | 47.6 | 53.8 | 1.0× | 449 | 5.4 |
| bykit find --all | 8 | 28,349 | 28,357 | base | 100% | 48.7 | 46.5 | 50.3 | — | 396 | 5.7 |
| rtk rg -n | 8 | 5,054 | 5,062 | -82% | 12% | 98.4 | 92.1 | 103 | 2.0× | 384 | 4.2 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -81% | 0% | 978 | 939 | 1,021 | 20.1× | 864 | 8.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -83% | 12% | 850 | 811 | 903 | 17.5× | 830 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +47% | 100% | 52.3 | 48.4 | 56.3 | 1.1× | 358 | 4.1 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 4,053 | 4,062 | base | 100% | 17.8 | 16.4 | 20.2 | — | 14.6 | 4.9 |
| bykit read --outline --all | 11 | 4,062 | 4,073 | +0% | 100% | 17.4 | 16.1 | 20.0 | 1.0× | 14.6 | 5.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -92% | 0% | 29.8 | 28.0 | 30.5 | 1.7× | 19.8 | 3.2 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1512% | 0% | 30.8 | 29.1 | 32.2 | 1.7× | 17.7 | 3.5 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1680% | 100% | 28.0 | 27.1 | 29.4 | 1.6× | 17.7 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 8.9 | 7.6 | 9.5 | — | 7.3 | 1.0 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 28.5 | 26.1 | 31.4 | 3.2× | 14.6 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 28.0 | 26.3 | 31.3 | 3.1× | 15.6 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 681 | 684 | base | 100% files named | 72.8 | 68.0 | 77.7 | — | 144 | 13.6 |
| rtk git diff | 4 | 7,929 | 7,933 | +1060% | 100% files named | 143 | 139 | 155 | 2.0× | 151 | 13.0 |
| rtk git status ¹ | 4 | 702 | 706 | +3% | 100% files named | 88.0 | 84.8 | 92.8 | 1.2× | 123 | 12.7 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | +42% | 100% files named | 54.1 | 48.4 | 58.2 | 0.7× | 99.0 | 12.6 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 153 | 161 | base | 100% | 63.1 | 57.2 | 67.5 | — | 53.1 | 5.9 |
| rtk test | 7 | 127 | 134 | -17% | 14% | 86.1 | 81.9 | 90.2 | 1.4× | 45.8 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | +51149% | 57% | 90.9 | 83.5 | 98.2 | 1.4× | 66.7 | 5.8 |
| rtk summary | 7 | 131 | 138 | -14% | 57% | 399 | 355 | 409 | 6.3× | 365 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | +67008% | 100% | 33.8 | 31.2 | 37.6 | 0.5× | 20.8 | 5.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 123 | 131 | base | 100% | 1,046 | 1,008 | 1,091 | — | 897 | 46.1 |
| rtk pytest | 3 | 189 | 192 | +47% | 100% | 1,067 | 1,028 | 1,087 | 1.0× | 904 | 46.0 |
| raw pytest | 4 | 449 | 453 | +246% | 100% | 1,007 | 991 | 1,014 | 1.0× | 866 | 46.2 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 137 | 143 | base | 100% | 110 | 101 | 111 | — | 114 | 3.2 |
| rtk cargo test | 4 | 214 | 218 | +52% | 100% | 137 | 126 | 141 | 1.3× | 125 | 4.4 |
| raw cargo test | 2 | 2,998 | 3,000 | +1998% | 100% | 78.6 | 73.9 | 80.2 | 0.7× | 87.1 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows 11, bare metal**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 83 | 92 | base | 100% | 555 | 544 | 561 | — | 1,185 | 228.9 |
| rtk tsc | 7 | 112 | 119 | +29% | 100% | 570 | 560 | 581 | 1.0× | 1,188 | 229.3 |
| raw tsc | 5 | 80 | 85 | -8% | 100% | 537 | 521 | 545 | 1.0× | 1,181 | 229.3 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 82 | 88 | base | 100% | 264 | 259 | 273 | — | 292 | 86.8 |
| rtk lint eslint | 5 | 110 | 115 | +31% | 100% | 286 | 278 | 290 | 1.1× | 310 | 86.6 |
| raw eslint | 2 | 166 | 168 | +91% | 100% | 231 | 226 | 235 | 0.9× | 268 | 86.5 |

#### Vitest: 30 test files, 3 failing

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 155 | 162 | base | 100% | 680 | 664 | 692 | — | 5,268 | 139.4 |
| rtk vitest ¹ | 5 | 52 | 57 | -65% | 0% | 701 | 691 | 714 | 1.0× | 5,382 | 139.5 |
| raw vitest | 3 | 721 | 724 | +347% | 100% | 670 | 641 | 675 | 1.0× | 5,355 | 139.3 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows 11, bare metal**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 163 | 169 | base | 100% | 1,490 | 1,460 | 1,505 | — | 18,103 | 118.6 |
| rtk npm test | 4 | 551 | 555 | +228% | 100% | 1,506 | 1,450 | 1,511 | 1.0× | 18,223 | 117.8 |
| rtk test npm test | 5 | 104 | 109 | -36% | 57% | 1,520 | 1,500 | 1,544 | 1.0× | 18,094 | 118.3 |
| rtk jest | 3 | 1,702 | 1,705 | +909% | 100% | 1,229 | 1,207 | 1,280 | 0.8× | 17,768 | 118.4 |
| raw npm test | 2 | 556 | 558 | +230% | 100% | 1,454 | 1,412 | 1,497 | 1.0× | 17,788 | 118.0 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows 11, bare metal**

5 timed runs after 1 warmup; both tools drive `msedge.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 143 | 185 | base | 4/4 PNGs | 985 | 966 | 999 | — | 2,931 | 134.7 |
| agent-browser (12 calls) ¹ | 113 | 184 | 297 | +61% | 4/4 PNGs | 1,400 | 1,311 | 1,779 | 1.4× | 3,891 | 154.7 |
| agent-browser batch (1 call) | 119 | 184 | 303 | +64% | 4/4 PNGs | 1,182 | 1,141 | 1,231 | 1.2× | 3,528 | 155.4 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 926 | 874 | 948 | — | 3,003 | 127.7 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 1,116 | 1,073 | 1,128 | 1.2× | 3,112 | 123.9 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 1,107 | 1,075 | 1,121 | 1.2× | 3,616 | 134.5 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 1,095 | 1,023 | 1,104 | 1.2× | 3,278 | 131.6 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 126 | 125 | 128 | 0.1× | 34.4 | 3.4 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 930 | 872 | 989 | — | 3,438 | 164.7 |
| agent-browser (4 calls) | 32 | 155 | 187 | +11% | 100% | 1,100 | 1,058 | 1,210 | 1.2× | 3,744 | 156.9 |
| agent-browser batch (1 call) | 34 | 157 | 191 | +14% | 100% | 1,191 | 1,084 | 1,193 | 1.3× | 3,659 | 155.4 |

#### Accessibility tree of the whole page

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 916 | 863 | 971 | — | 3,366 | 165.6 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 1,158 | 1,086 | 1,176 | 1.3× | 3,803 | 157.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 1,123 | 1,018 | 1,191 | 1.2× | 3,703 | 156.4 |

#### Accessibility tree of one form

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 912 | 877 | 913 | — | 3,216 | 167.2 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 1,147 | 1,097 | 1,148 | 1.3× | 3,812 | 156.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 1,158 | 1,000 | 1,186 | 1.3× | 3,884 | 155.7 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows 11, bare metal**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 17.6 | 18.0 |
| console | 16.9 | 19.7 |
| screenshot #card | 41.6 | 44.5 |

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
