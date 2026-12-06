# Old bykit against new bykit

- environment: bykit old: bykit 0.4.0; bykit new: bykit 0.4.1; os: macOS 27.0.1; machine: arm64; logical CPUs: 18; commit: unknown; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.54.0; python: 3.14.4; node: v26.8.1; browser: Google Chrome Google Chrome 158.0.8127.108
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**macOS, Apple M5 Pro**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 41.2 | 48.0 | 38.9-42.6 | 35.9-50.0 | 197 | 10.0 |
| new | 40.9 | 45.1 | 39.9-43.1 | 35.5-51.4 | 198 | 10.0 |
| floor: git diff --no-ext-diff --no-textconv --numstat --no-relative -z --no-renames HEAD -- | 15.7 | 18.7 | 15.0-16.7 | 14.5-21.8 | — | — |
| floor: git status --porcelain=v1 -z --untracked-files=all -- | 22.1 | 26.1 | 21.7-23.3 | 20.7-32.3 | — | — |
| floor: all 2 at once (the lowest time for running these commands) | 32.9 | 36.2 | 32.5-33.7 | 31.5-45.7 | — | — |
| floor: git diff --stat | 15.9 | 20.0 | 15.5-17.0 | 15.0-20.7 | — | — |

new - old: +0.7 ms (+1.7% of old's median), 95% interval -1.1 to +1.9 ms: no clear difference (the interval includes 0)

#### find useTranslation --all (large workspace)

**macOS, Apple M5 Pro**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 42.0 | 43.1 | 41.8-42.7 | 41.0-76.2 | 443 | 8.6 |
| new | 42.0 | 43.1 | 41.6-42.6 | 41.0-45.0 | 428 | 8.6 |

new - old: +0.0 ms (+0.1% of old's median), 95% interval -0.5 to +0.3 ms: no clear difference (the interval includes 0)

#### page URL (cold: one browser per call)

**macOS, Apple M5 Pro**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 408 | 433 | 399-421 | 389-459 | 569 | 197.3 |
| new | 416 | 461 | 406-429 | 390-500 | 581 | 197.4 |

new - old: +8.7 ms (+2.1% of old's median), 95% interval -0.4 to +18.5 ms: no clear difference (the interval includes 0)

#### shot URL (cold: one browser per call)

**macOS, Apple M5 Pro**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 492 | 523 | 475-500 | 465-567 | 628 | 205.6 |
| new | 492 | 518 | 484-508 | 451-682 | 636 | 205.6 |

new - old: -1.1 ms (-0.2% of old's median), 95% interval -8.6 to +10.6 ms: no clear difference (the interval includes 0)

#### page --session, warm, no --click

**macOS, Apple M5 Pro**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 16.6 | 20.1 | 15.6-17.5 | 14.6-28.6 | 9.9 | 5.3 |
| new | 17.1 | 22.4 | 16.2-18.3 | 15.5-23.5 | 9.9 | 5.5 |

new - old: +0.3 ms (+1.8% of old's median), 95% interval -0.6 to +1.0 ms: no clear difference (the interval includes 0)

#### page --session, warm, with --click

**macOS, Apple M5 Pro**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 72.4 | 77.7 | 71.4-75.8 | 68.4-94.5 | 11.5 | 5.3 |
| new | 72.6 | 79.7 | 70.6-76.8 | 67.9-85.9 | 11.7 | 5.6 |

new - old: -0.0 ms (-0.0% of old's median), 95% interval -1.7 to +2.2 ms: no clear difference (the interval includes 0)
