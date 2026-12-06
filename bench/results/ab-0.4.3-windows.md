# Old bykit against new bykit

- environment: bykit old: bykit 0.4.2; bykit new: bykit 0.4.3; os: Windows 11; machine: AMD64; logical CPUs: 32; commit: 79a1540; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; process accounting: job object; browser: msedge.exe 158.0.4370.61
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 79.5 | 86.2 | 77.6-82.2 | 72.6-90.3 | 163 | 13.6 |
| new | 79.1 | 84.0 | 75.9-81.3 | 73.0-94.4 | 152 | 13.6 |
| floor: git diff --no-color --no-ext-diff --no-textconv --no-relative --find-renames --raw --numstat -z HEAD -- | 62.4 | 66.6 | 60.1-64.2 | 56.5-80.0 | — | — |
| floor: git ls-files -t -z --others --unmerged --exclude-standard --full-name -- :/ | 48.0 | 51.0 | 46.9-49.6 | 45.5-52.6 | — | — |
| floor: all 2 at once (the lowest time for running these commands) | 66.0 | 79.8 | 63.7-72.4 | 62.1-94.7 | — | — |
| floor: git diff --stat | 57.1 | 64.7 | 55.3-59.9 | 52.6-75.0 | — | — |

new - old: -0.1 ms (-0.1% of old's median), 95% interval -2.7 to +1.2 ms: no clear difference (the interval includes 0)

#### find useTranslation --all (large workspace)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 55.6 | 58.2 | 54.6-57.1 | 51.8-73.2 | 459 | 5.4 |
| new | 55.0 | 57.6 | 54.1-55.9 | 51.6-58.8 | 440 | 5.4 |

new - old: -0.3 ms (-0.6% of old's median), 95% interval -1.7 to +0.6 ms: no clear difference (the interval includes 0)

#### page URL (cold: one browser per call)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 784 | 837 | 753-805 | 732-1,221 | 3,150 | 114.2 |
| new | 769 | 821 | 738-792 | 716-2,010 | 3,211 | 114.1 |

new - old: -1.6 ms (-0.2% of old's median), 95% interval -23.4 to +7.7 ms: no clear difference (the interval includes 0)

#### shot URL (cold: one browser per call)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 883 | 953 | 846-914 | 824-999 | 3,372 | 138.5 |
| new | 873 | 948 | 844-914 | 822-976 | 3,242 | 138.6 |

new - old: -4.6 ms (-0.5% of old's median), 95% interval -20.6 to +14.5 ms: no clear difference (the interval includes 0)

#### page --session, warm, no --click

**Windows 11, bare metal**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 22.5 | 26.6 | 21.8-23.8 | 20.1-35.0 | 14.1 | 1.2 |
| new | 23.8 | 26.6 | 23.0-24.6 | 20.3-47.9 | 16.1 | 1.1 |

new - old: +1.5 ms (+6.9% of old's median), 95% interval +0.6 to +2.1 ms: slower

#### page --session, warm, with --click

**Windows 11, bare metal**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 78.0 | 92.2 | 76.8-90.0 | 75.1-109 | 17.7 | 1.2 |
| new | 77.3 | 91.1 | 76.6-80.0 | 75.6-92.7 | 18.8 | 1.2 |

new - old: -0.7 ms (-0.9% of old's median), 95% interval -2.0 to +0.4 ms: no clear difference (the interval includes 0)
