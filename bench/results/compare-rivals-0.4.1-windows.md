# bykit vs RTK and agent-browser: speed and tokens

- environment: os: Windows 11; machine: AMD64; logical CPUs: 32; bykit: bykit 0.4.1; commit: 6b6a9b9 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; rtk: rtk 1.3.0; agent-browser: agent-browser 0.45.0; browser: msedge.exe 158.0.4370.61
- tokens: tiktoken o200k_base; CLI rows: median of 15 runs after 2 warmups, arms interleaved; browser rows: 5 runs
- written tok = what the agent types (summed over every call); output tok = what it reads back
- RTK state went to a temp dir (RTK_DB_PATH and friends); agent-browser used a fresh session and temp profile per run

## Scale: small

200 source files, a 30-method class file, 300-line test output.

#### Search: every `useTranslation` (80 hits in 40 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,236 | 1,242 | -21% | 76% | 21.5 | 19.6 | 22.7 | 1.0× | 41.7 | 3.8 |
| bykit find --all | 8 | 1,562 | 1,570 | base | 100% | 21.4 | 20.2 | 23.0 | — | 32.3 | 3.8 |
| rtk rg -n | 8 | 2,026 | 2,034 | +30% | 100% | 45.1 | 41.9 | 48.1 | 2.1× | 38.5 | 3.1 |
| rtk grep -rn ¹ | 8 | 5,304 | 5,312 | +238% | 0% | 147 | 141 | 155 | 6.9× | 124 | 5.9 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 1,858 | 1,871 | +19% | 100% | 122 | 112 | 127 | 5.7× | 116 | 5.9 |
| rg -n (no wrapper) | 6 | 2,026 | 2,032 | +29% | 100% | 19.1 | 17.0 | 20.6 | 0.9× | 18.8 | 3.0 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 976-line file (37 declarations)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 769 | 778 | base | 100% | 20.9 | 19.3 | 21.8 | — | 15.6 | 4.8 |
| bykit read --outline --all | 11 | 775 | 786 | +1% | 100% | 20.6 | 18.3 | 21.9 | 1.0× | 17.7 | 4.7 |
| rtk read -m 100 ¹ | 11 | 615 | 626 | -20% | 22% | 25.5 | 24.3 | 27.9 | 1.2× | 19.8 | 2.9 |
| rtk read --level aggressive | 10 | 10,931 | 10,941 | +1306% | 0% | 27.6 | 24.6 | 28.8 | 1.3× | 26.0 | 2.7 |
| rtk read (default) | 7 | 12,154 | 12,161 | +1463% | 100% | 25.6 | 24.0 | 27.0 | 1.2× | 18.8 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 11.7 | 11.0 | 13.2 | — | 8.3 | 1.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 24.8 | 22.3 | 26.5 | 2.1× | 19.8 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 24.5 | 23.2 | 27.0 | 2.1× | 22.9 | 2.5 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (8 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 141 | 144 | base | 100% files named | 65.2 | 60.8 | 69.2 | — | 101 | 3.9 |
| rtk git diff | 4 | 2,372 | 2,376 | +1550% | 100% files named | 116 | 112 | 122 | 1.8× | 101 | 3.2 |
| rtk git status ¹ | 4 | 90 | 94 | -35% | 100% files named | 87.9 | 84.1 | 90.6 | 1.3× | 68.8 | 3.9 |
| git diff --stat (no wrapper) | 4 | 140 | 144 | +0% | 100% files named | 43.0 | 40.9 | 47.4 | 0.7× | 40.6 | 2.2 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (300 lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 687 | 695 | base | 100% | 91.7 | 86.9 | 99.6 | — | 65.6 | 5.8 |
| rtk test | 7 | 118 | 125 | -82% | 14% | 75.0 | 71.3 | 77.0 | 0.8× | 52.1 | 5.8 |
| rtk err | 7 | 4,507 | 4,514 | +549% | 57% | 74.8 | 69.7 | 78.2 | 0.8× | 63.5 | 5.8 |
| rtk summary | 7 | 121 | 128 | -82% | 57% | 113 | 107 | 119 | 1.2× | 102 | 5.8 |
| raw output | 4 | 6,036 | 6,040 | +769% | 100% | 38.9 | 36.6 | 41.6 | 0.4× | 29.2 | 5.8 |

## Scale: large

4,000 source files, a 170-method class file, 5,000-line test output.

#### Search: every `useTranslation` (1600 hits in 800 files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit find (page 1) | 6 | 1,254 | 1,260 | -96% | 4% | 58.1 | 55.1 | 61.5 | 1.0× | 492 | 5.7 |
| bykit find --all | 8 | 31,549 | 31,557 | base | 100% | 57.7 | 53.4 | 59.8 | — | 517 | 5.7 |
| rtk rg -n | 8 | 5,054 | 5,062 | -84% | 12% | 96.0 | 88.1 | 102 | 1.7× | 477 | 4.4 |
| rtk grep -rn ¹ | 8 | 5,309 | 5,317 | -83% | 0% | 1,212 | 1,150 | 1,310 | 21.0× | 1,133 | 8.6 |
| rtk grep -rn (excl. node_modules) ¹ | 13 | 4,720 | 4,733 | -85% | 12% | 1,082 | 1,006 | 1,095 | 18.8× | 1,053 | 6.0 |
| rg -n (no wrapper) | 6 | 41,732 | 41,738 | +32% | 100% | 60.2 | 55.7 | 63.8 | 1.0× | 473 | 4.2 |

¹ rtk grep -rn: runs grep, which does not read .gitignore: RTK's output limit goes to the node_modules hits · rtk grep -rn (excl. node_modules): searches what bykit and rg search

#### Understand a 5,498-line file (205 declarations)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit read --outline | 9 | 1,164 | 1,173 | -74% | 18% | 22.7 | 21.4 | 24.4 | 1.0× | 18.8 | 5.1 |
| bykit read --outline --all | 11 | 4,435 | 4,446 | base | 100% | 23.2 | 20.8 | 25.8 | — | 16.7 | 5.0 |
| rtk read -m 100 ¹ | 11 | 311 | 322 | -93% | 0% | 28.3 | 25.9 | 29.7 | 1.2× | 24.0 | 3.4 |
| rtk read --level aggressive | 10 | 65,471 | 65,481 | +1373% | 0% | 28.6 | 25.2 | 30.8 | 1.2× | 21.9 | 3.6 |
| rtk read (default) | 7 | 72,294 | 72,301 | +1526% | 100% | 26.4 | 24.3 | 29.4 | 1.1× | 21.9 | 2.5 |

¹ rtk read -m 100: structural preview capped at 100 lines

#### Read `scripts` from package.json

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit json package.json scripts | 6 | 59 | 65 | base | 100% | 12.9 | 11.3 | 14.5 | — | 7.3 | 1.3 |
| rtk json package.json ¹ | 5 | 698 | 703 | +982% | 100% | 26.6 | 23.5 | 28.3 | 2.1× | 19.8 | 2.5 |
| rtk json --keys-only | 8 | 259 | 267 | +311% | 0% | 26.1 | 23.4 | 28.4 | 2.0× | 20.8 | 2.6 |

¹ rtk json package.json: RTK has no key query: it prints the whole file compacted

#### What changed? (60 modified files)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit diff | 3 | 1,065 | 1,068 | base | 100% files named | 90.2 | 87.2 | 97.2 | — | 196 | 13.3 |
| rtk git diff | 4 | 7,929 | 7,933 | +643% | 100% files named | 173 | 166 | 192 | 1.9× | 189 | 13.0 |
| rtk git status ¹ | 4 | 702 | 706 | -34% | 100% files named | 104 | 98.2 | 105 | 1.1× | 151 | 12.7 |
| git diff --stat (no wrapper) | 4 | 968 | 972 | -9% | 100% files named | 66.7 | 63.3 | 70.3 | 0.7× | 85.4 | 12.6 |

¹ rtk git status: names the files but gives no line counts

#### Generic test output, not a known runner (5,000 lines, 3 different failures)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- | 8 | 752 | 760 | base | 100% | 99.5 | 94.9 | 105 | — | 78.1 | 5.8 |
| rtk test | 7 | 127 | 134 | -82% | 14% | 78.6 | 75.4 | 88.8 | 0.8× | 69.8 | 5.8 |
| rtk err | 7 | 82,504 | 82,511 | +10757% | 57% | 86.4 | 80.8 | 93.1 | 0.9× | 84.4 | 5.9 |
| rtk summary | 7 | 131 | 138 | -82% | 57% | 432 | 416 | 478 | 4.3× | 423 | 5.8 |
| raw output | 4 | 108,040 | 108,044 | +14116% | 100% | 42.6 | 40.2 | 46.6 | 0.4× | 24.0 | 5.8 |

## Real test runners


#### Real pytest suite (300 tests, 3 failing)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- pytest | 8 | 122 | 130 | base | 100% | 1,394 | 1,342 | 1,439 | — | 1,134 | 46.2 |
| rtk pytest | 3 | 193 | 196 | +51% | 100% | 1,372 | 1,355 | 1,381 | 1.0× | 1,163 | 46.3 |
| raw pytest | 4 | 448 | 452 | +248% | 100% | 1,326 | 1,257 | 1,351 | 1.0× | 1,105 | 45.8 |

#### Real cargo test suite (300 tests, 3 failing; build done beforehand)

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- cargo test | 6 | 136 | 142 | base | 100% | 153 | 148 | 159 | — | 172 | 13.9 |
| rtk cargo test | 4 | 216 | 220 | +55% | 100% | 130 | 126 | 133 | 0.9× | 141 | 4.3 |
| raw cargo test | 2 | 2,998 | 3,000 | +2013% | 100% | 93.6 | 88.0 | 94.5 | 0.6× | 107 | 3.2 |

#### TypeScript: tsc on 40 files, 3 errors

**Windows 11, bare metal**

Correct = every file and message. The total is not scored: tsc prints none when piped.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- tsc | 9 | 121 | 130 | base | 100% | 692 | 671 | 706 | — | 1,312 | 229.0 |
| rtk tsc | 7 | 112 | 119 | -8% | 100% | 659 | 647 | 663 | 1.0× | 1,312 | 228.8 |
| raw tsc | 5 | 80 | 85 | -35% | 100% | 629 | 619 | 638 | 0.9× | 1,344 | 228.7 |

#### ESLint on 40 files, 2 errors and 1 warning

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- eslint | 6 | 120 | 126 | base | 100% | 348 | 345 | 350 | — | 384 | 87.5 |
| rtk lint eslint | 5 | 110 | 115 | -9% | 100% | 325 | 317 | 342 | 0.9× | 373 | 87.8 |
| raw eslint | 2 | 163 | 165 | +31% | 100% | 299 | 285 | 305 | 0.9× | 337 | 87.0 |

#### Vitest: 30 test files, 3 failing

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- vitest | 7 | 154 | 161 | base | 100% | 854 | 836 | 890 | — | 6,201 | 140.1 |
| rtk vitest ¹ | 5 | 51 | 56 | -65% | 0% | 822 | 801 | 856 | 1.0× | 6,076 | 140.8 |
| raw vitest | 3 | 720 | 723 | +349% | 100% | 815 | 764 | 823 | 1.0× | 6,033 | 138.9 |

¹ rtk vitest: if RTK cannot parse this Vitest version's report it prints only a passthrough notice

#### jest through `npm test`: 30 test files, 3 failing

**Windows 11, bare metal**

real jest 30.5.2.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit run -- npm test | 6 | 161 | 167 | base | 100% | 1,899 | 1,771 | 1,934 | — | 19,210 | 118.7 |
| rtk npm test | 4 | 546 | 550 | +229% | 100% | 1,895 | 1,792 | 1,910 | 1.0× | 19,531 | 118.1 |
| rtk test npm test | 5 | 106 | 111 | -34% | 57% | 1,865 | 1,746 | 1,924 | 1.0× | 19,071 | 118.7 |
| rtk jest | 3 | 1,697 | 1,700 | +918% | 100% | 1,530 | 1,462 | 1,556 | 0.8× | 18,953 | 118.1 |
| raw npm test | 2 | 558 | 560 | +235% | 100% | 1,811 | 1,729 | 1,870 | 1.0× | 19,038 | 118.7 |

## Browser: bykit vs agent-browser


#### Screenshot one element: 2 themes × 2 widths (4 PNGs)

**Windows 11, bare metal**

5 timed runs after 1 warmup; both tools drive `msedge.exe`. Old PNGs are deleted before every run; correct = the worst run.

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit shot URL (1 call) | 42 | 142 | 184 | base | 4/4 PNGs | 1,054 | 991 | 1,088 | — | 3,944 | 137.0 |
| agent-browser (12 calls) ¹ | 113 | 180 | 293 | +59% | 4/4 PNGs | 1,416 | 1,360 | 1,520 | 1.3× | 4,531 | 158.2 |
| agent-browser batch (1 call) | 119 | 180 | 299 | +62% | 4/4 PNGs | 1,191 | 1,172 | 1,250 | 1.1× | 4,150 | 157.1 |

¹ agent-browser (12 calls): open, set media/viewport, 4 screenshots, close; the first call starts the daemon and browser

#### Probe a page: click, read text, collect console errors

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 25 | 65 | 90 | base | 100% | 712 | 698 | 715 | — | 3,453 | 102.5 |
| bykit page --session (2 calls) ¹ | 36 | 74 | 110 | +22% | 100% | 952 | 911 | 959 | 1.3× | 3,834 | 115.5 |
| agent-browser (6 calls) | 36 | 52 | 88 | -2% | 100% | 889 | 861 | 932 | 1.2× | 3,953 | 128.7 |
| agent-browser batch (1 call) | 37 | 52 | 89 | -1% | 100% | 828 | 805 | 854 | 1.2× | 3,791 | 115.8 |
| agent-browser read (1 call) ¹ | 16 | 12 | 28 | -69% | 50% | 133 | 133 | 136 | 0.2× | 37.5 | 3.4 |

¹ bykit page --session (2 calls): the first call starts the session browser, the second closes it · agent-browser read (1 call): plain HTTP fetch, no JavaScript: no click, no console, and it shows hidden text

#### Network: which requests did the page make, and which failed?

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 27 | 141 | 168 | base | 100% | 758 | 691 | 762 | — | 3,419 | 100.6 |
| agent-browser (4 calls) | 32 | 155 | 187 | +11% | 100% | 923 | 889 | 935 | 1.2× | 4,088 | 126.3 |
| agent-browser batch (1 call) | 34 | 159 | 193 | +15% | 100% | 870 | 800 | 874 | 1.1× | 3,919 | 125.8 |

#### Accessibility tree of the whole page

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 29 | 119 | 148 | base | 100% | 679 | 658 | 956 | — | 3,291 | 100.3 |
| agent-browser (4 calls) | 31 | 147 | 178 | +20% | 100% | 1,085 | 919 | 1,120 | 1.6× | 4,041 | 126.2 |
| agent-browser batch (1 call) | 33 | 147 | 180 | +22% | 100% | 1,006 | 820 | 1,188 | 1.5× | 3,903 | 125.8 |

#### Accessibility tree of one form

**Windows 11, bare metal**

| arm | written tok | output tok | total tok | vs base | correct | median ms | min ms | p90 ms | × base time | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bykit page (1 call) | 32 | 81 | 113 | base | 100% | 946 | 916 | 991 | — | 3,634 | 166.4 |
| agent-browser (4 calls) | 36 | 95 | 131 | +16% | 100% | 1,243 | 1,203 | 1,260 | 1.3× | 4,300 | 160.5 |
| agent-browser batch (1 call) | 37 | 95 | 132 | +17% | 100% | 1,177 | 1,141 | 1,193 | 1.2× | 4,319 | 147.8 |

#### Per-call latency once the page is open (agent-browser daemon / bykit session warm)

**Windows 11, bare metal**

30 runs per call after 2 warmups, the two tools alternating.

| call | agent-browser median ms | bykit --session median ms |
|---|---:|---:|
| get text body | 22.8 | 25.6 |
| console | 20.7 | 25.7 |
| screenshot #card | 41.7 | 46.6 |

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
