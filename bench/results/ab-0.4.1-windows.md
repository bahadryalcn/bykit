# Old bykit against new bykit

- environment: bykit old: bykit 0.4.0; bykit new: bykit 0.4.1; os: Windows 11; machine: AMD64; logical CPUs: 32; commit: 6b6a9b9 + uncommitted changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; browser: msedge.exe 158.0.4370.61
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 89.8 | 107 | 85.3-96.5 | 80.4-152 | 196 | 13.2 |
| new | 93.8 | 112 | 86.4-99.7 | 81.9-143 | 225 | 13.2 |
| floor: git status --porcelain=v1 -z --untracked-files=all -- | 47.1 | 53.8 | 43.2-49.9 | 38.9-59.2 | — | — |
| floor: git diff --no-ext-diff --no-textconv --numstat --no-relative -z --no-renames HEAD -- | 69.0 | 90.0 | 65.6-76.7 | 57.9-98.2 | — | — |
| floor: all 2 at once (the lowest time for running these commands) | 77.8 | 93.4 | 72.6-85.1 | 66.8-103 | — | — |
| floor: git diff --stat | 66.1 | 72.7 | 63.1-70.7 | 55.3-74.1 | — | — |

new - old: +1.1 ms (+1.2% of old's median), 95% interval -2.0 to +4.9 ms: no clear difference (the interval includes 0)

#### find useTranslation --all (large workspace)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 58.1 | 65.4 | 55.3-60.2 | 53.5-68.7 | 440 | 5.6 |
| new | 59.4 | 63.4 | 57.5-61.9 | 54.1-72.8 | 484 | 5.7 |

new - old: +1.5 ms (+2.6% of old's median), 95% interval -0.2 to +3.3 ms: no clear difference (the interval includes 0)

#### page URL (cold: one browser per call)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 802 | 867 | 695-839 | 608-1,187 | 3,474 | 99.4 |
| new | 762 | 892 | 707-851 | 610-1,145 | 3,545 | 100.0 |

new - old: -10.1 ms (-1.3% of old's median), 95% interval -21.6 to +22.2 ms: no clear difference (the interval includes 0)

#### shot URL (cold: one browser per call)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 1,019 | 1,150 | 950-1,058 | 894-1,180 | 3,751 | 138.9 |
| new | 968 | 1,159 | 939-1,036 | 896-2,112 | 3,688 | 139.1 |

new - old: -20.7 ms (-2.0% of old's median), 95% interval -33.2 to -3.2 ms: faster

#### page --session, warm, no --click

**Windows 11, bare metal**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 21.2 | 26.7 | 19.5-23.6 | 17.9-30.5 | 9.9 | 1.3 |
| new | 22.5 | 25.0 | 19.6-23.7 | 18.3-28.3 | 12.0 | 1.3 |

new - old: +0.3 ms (+1.4% of old's median), 95% interval -0.7 to +1.9 ms: no clear difference (the interval includes 0)

#### page --session, warm, with --click

**Windows 11, bare metal**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 77.8 | 93.2 | 76.8-87.3 | 75.0-139 | 16.1 | 1.3 |
| new | 78.8 | 92.4 | 77.5-80.3 | 75.5-141 | 15.1 | 1.3 |

new - old: +0.9 ms (+1.1% of old's median), 95% interval -0.0 to +2.0 ms: no clear difference (the interval includes 0)
