# Old bykit against new bykit

- environment: bykit old: bykit 0.4.2; bykit new: bykit 0.4.3; os: macOS 27.0.1; machine: arm64; logical CPUs: 18; commit: unknown; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.54.0; python: 3.14.4; node: v26.8.1; process accounting: wait4 and sampled descendants; browser: Google Chrome Google Chrome 158.0.8127.108
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**macOS, Apple M5 Pro**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 27.8 | 32.3 | 26.8-29.7 | 25.3-38.2 | 66.4 | 9.8 |
| new | 27.4 | 31.6 | 26.6-29.3 | 25.1-52.4 | 65.3 | 9.8 |
| floor: git diff --no-color --no-ext-diff --no-textconv --no-relative --find-renames --raw --numstat -z HEAD -- | 16.4 | 22.0 | 15.9-18.9 | 15.5-25.2 | — | — |
| floor: git ls-files -t -z --others --unmerged --exclude-standard --full-name -- :/ | 18.8 | 21.0 | 18.2-19.7 | 17.8-27.9 | — | — |
| floor: all 2 at once (the lowest time for running these commands) | 23.3 | 26.7 | 22.3-24.5 | 21.9-32.7 | — | — |
| floor: git diff --stat | 16.6 | 19.7 | 16.1-17.5 | 15.4-21.7 | — | — |

new - old: -0.3 ms (-1.0% of old's median), 95% interval -0.9 to +0.3 ms: no clear difference (the interval includes 0)

#### find useTranslation --all (large workspace)

**macOS, Apple M5 Pro**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 44.7 | 50.9 | 43.5-45.4 | 41.8-62.2 | 441 | 9.3 |
| new | 44.7 | 49.9 | 43.7-45.9 | 42.1-65.2 | 441 | 9.1 |

new - old: -0.2 ms (-0.5% of old's median), 95% interval -0.5 to +0.7 ms: no clear difference (the interval includes 0)

#### page URL (cold: one browser per call)

**macOS, Apple M5 Pro**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 451 | 517 | 433-497 | 402-547 | 1,087 | 197.9 |
| new | 447 | 508 | 433-477 | 389-540 | 1,083 | 197.8 |

new - old: -4.8 ms (-1.1% of old's median), 95% interval -12.0 to +11.7 ms: no clear difference (the interval includes 0)

#### shot URL (cold: one browser per call)

**macOS, Apple M5 Pro**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 525 | 585 | 508-551 | 449-645 | 1,376 | 205.5 |
| new | 537 | 584 | 517-550 | 470-617 | 1,417 | 205.4 |

new - old: +12.7 ms (+2.4% of old's median), 95% interval -12.2 to +31.2 ms: no clear difference (the interval includes 0)

#### page --session, warm, no --click

**macOS, Apple M5 Pro**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 9.3 | 11.1 | 9.0-10.0 | 8.5-11.8 | 4.3 | 4.9 |
| new | 9.9 | 12.0 | 9.1-11.1 | 8.4-12.7 | 4.3 | 5.0 |

new - old: +0.2 ms (+2.1% of old's median), 95% interval -0.2 to +1.7 ms: no clear difference (the interval includes 0)

#### page --session, warm, with --click

**macOS, Apple M5 Pro**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 63.5 | 67.3 | 62.1-65.5 | 60.5-67.8 | 5.5 | 5.0 |
| new | 63.0 | 66.0 | 61.4-64.4 | 60.7-70.3 | 5.2 | 5.0 |

new - old: -0.6 ms (-0.9% of old's median), 95% interval -1.8 to +0.3 ms: no clear difference (the interval includes 0)
