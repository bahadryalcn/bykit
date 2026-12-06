# Old bykit against new bykit

- environment: bykit old: bykit 0.4.1; bykit new: bykit 0.4.2; os: Windows 11; machine: AMD64; logical CPUs: 32; commit: f55b230; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; browser: msedge.exe 158.0.4370.61
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**Windows 11, bare metal**

Output: MISMATCH in 30 of 60 runs: old differs from the first new run: stdout `-src/features/badge0/ Table107.tsx +2 -1, Table11.tsx +4 -3, Table119.tsx +5 -4, Table23.tsx +4 -3, Table35.tsx +2 -1` / `-src/features/badge0/ Table47.tsx +3 -2, Table59.tsx +2 -1, Table71.tsx +3 -2, Table83.tsx +3 -2, Table95.tsx +5 -4`.

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 72.5 | 76.6 | 71.6-73.9 | 67.7-356 | 156 | 13.2 |
| new | 73.5 | 79.6 | 71.1-74.7 | 68.9-551 | 128 | 13.6 |
| floor: git diff --no-color --no-ext-diff --no-textconv --no-relative --find-renames --raw --numstat -z HEAD -- | 57.3 | 62.4 | 56.6-60.8 | 52.8-63.8 | — | — |
| floor: git ls-files -t -z --others --unmerged --exclude-standard --full-name -- :/ | 46.3 | 50.9 | 44.8-47.3 | 42.8-53.9 | — | — |
| floor: all 2 at once (the lowest time for running these commands) | 62.3 | 65.9 | 60.5-64.6 | 58.5-68.5 | — | — |
| floor: git diff --stat | 53.8 | 57.3 | 52.3-55.4 | 49.9-62.1 | — | — |

new - old: +0.7 ms (+1.0% of old's median), 95% interval -1.8 to +2.4 ms: no clear difference (the interval includes 0)

#### find useTranslation --all (large workspace)

**Windows 11, bare metal**

Output: MISMATCH in 30 of 60 runs: old differs from the first new run: stdout `-1600 matches in 800 files, ~97,700 chars` / `+1600 matches in 800 files, ~100,900 chars`.

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 51.4 | 54.9 | 49.1-53.3 | 47.7-56.4 | 408 | 5.6 |
| new | 50.6 | 54.9 | 49.9-53.0 | 48.4-55.9 | 388 | 5.5 |

new - old: +0.7 ms (+1.3% of old's median), 95% interval -0.4 to +1.3 ms: no clear difference (the interval includes 0)

#### page URL (cold: one browser per call)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 751 | 824 | 714-773 | 686-1,912 | 2,924 | 114.1 |
| new | 726 | 766 | 717-756 | 673-836 | 2,980 | 114.0 |

new - old: -13.4 ms (-1.8% of old's median), 95% interval -32.5 to +2.5 ms: no clear difference (the interval includes 0)

#### shot URL (cold: one browser per call)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 828 | 853 | 810-836 | 796-895 | 3,105 | 138.8 |
| new | 823 | 849 | 809-837 | 780-870 | 3,053 | 138.5 |

new - old: -3.3 ms (-0.4% of old's median), 95% interval -12.6 to +12.5 ms: no clear difference (the interval includes 0)

#### page --session, warm, no --click

**Windows 11, bare metal**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 18.8 | 21.6 | 17.6-19.7 | 15.8-39.7 | 13.5 | 1.3 |
| new | 17.7 | 20.4 | 17.1-18.9 | 16.1-33.8 | 9.9 | 1.2 |

new - old: -0.5 ms (-2.5% of old's median), 95% interval -1.1 to +0.2 ms: no clear difference (the interval includes 0)

#### page --session, warm, with --click

**Windows 11, bare metal**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 78.4 | 79.1 | 77.5-78.9 | 75.8-140 | 12.5 | 1.3 |
| new | 77.8 | 79.2 | 76.5-78.8 | 75.4-79.8 | 7.3 | 1.2 |

new - old: -0.6 ms (-0.8% of old's median), 95% interval -1.8 to +0.4 ms: no clear difference (the interval includes 0)

Note: the new binary's git commands differ from the ones noted from src/diff.rs; the floor uses the traced ones.

Note: the old binary runs other git commands: `git --no-pager -c core.quotepath=false diff --no-ext-diff --no-textconv --numstat --no-relative -z --no-renames HEAD --`; `git --no-pager -c core.quotepath=false status --porcelain=v1 -z --untracked-files=all --`.
