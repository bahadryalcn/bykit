# Old bykit against new bykit

- environment: bykit old: bykit 0.4.1; bykit new: bykit 0.4.2; os: macOS 27.0.1; machine: arm64; logical CPUs: 18; commit: unknown; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.54.0; python: 3.14.4; node: v26.8.1; process accounting: wait4 and sampled descendants; browser: Google Chrome Google Chrome 158.0.8127.108
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**macOS, Apple M5 Pro**

Output: MISMATCH in 30 of 60 runs: old differs from the first new run: stdout `-src/features/badge0/ Table107.tsx +2 -1, Table11.tsx +4 -3, Table119.tsx +5 -4, Table23.tsx +4 -3, Table35.tsx +2 -1` / `-src/features/badge0/ Table47.tsx +3 -2, Table59.tsx +2 -1, Table71.tsx +3 -2, Table83.tsx +3 -2, Table95.tsx +5 -4`.

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 40.1 | 44.9 | 39.2-43.0 | 35.1-50.1 | 199 | 10.1 |
| new | 27.0 | 29.8 | 26.2-28.5 | 25.1-35.9 | 64.0 | 9.8 |
| floor: git diff --no-color --no-ext-diff --no-textconv --no-relative --find-renames --raw --numstat -z HEAD -- | 15.7 | 20.6 | 15.1-17.1 | 14.6-22.5 | — | — |
| floor: git ls-files -t -z --others --unmerged --exclude-standard --full-name -- :/ | 18.2 | 20.7 | 17.8-18.9 | 17.0-28.3 | — | — |
| floor: all 2 at once (the lowest time for running these commands) | 22.9 | 26.1 | 21.6-24.2 | 21.1-34.1 | — | — |
| floor: git diff --stat | 16.1 | 19.4 | 15.5-16.9 | 14.6-20.0 | — | — |

new - old: -13.1 ms (-32.6% of old's median), 95% interval -13.8 to -12.3 ms: faster

#### find useTranslation --all (large workspace)

**macOS, Apple M5 Pro**

Output: MISMATCH in 30 of 60 runs: old differs from the first new run: stdout `-1600 matches in 800 files, ~97,700 chars` / `+1600 matches in 800 files, ~100,900 chars`.

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 42.3 | 43.2 | 41.8-42.8 | 40.9-43.4 | 426 | 8.6 |
| new | 42.6 | 43.5 | 41.9-43.4 | 41.1-80.3 | 443 | 9.2 |

new - old: +0.3 ms (+0.7% of old's median), 95% interval +0.0 to +0.7 ms: slower

#### page URL (cold: one browser per call)

**macOS, Apple M5 Pro**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 381 | 390 | 378-386 | 368-395 | 949 | 197.3 |
| new | 385 | 391 | 379-387 | 372-403 | 948 | 197.4 |

new - old: +1.6 ms (+0.4% of old's median), 95% interval -4.6 to +7.7 ms: no clear difference (the interval includes 0)

#### shot URL (cold: one browser per call)

**macOS, Apple M5 Pro**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 466 | 477 | 448-474 | 431-482 | 1,243 | 205.7 |
| new | 463 | 474 | 453-469 | 432-502 | 1,241 | 205.7 |

new - old: -3.3 ms (-0.7% of old's median), 95% interval -13.7 to +12.3 ms: no clear difference (the interval includes 0)

#### page --session, warm, no --click

**macOS, Apple M5 Pro**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 16.2 | 21.7 | 15.2-17.3 | 14.2-22.4 | 9.6 | 5.5 |
| new | 8.5 | 9.6 | 7.9-9.3 | 7.6-10.7 | 4.0 | 4.9 |

new - old: -7.2 ms (-44.4% of old's median), 95% interval -8.4 to -6.7 ms: faster

#### page --session, warm, with --click

**macOS, Apple M5 Pro**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 71.2 | 77.4 | 69.8-74.8 | 67.8-80.7 | 11.6 | 5.6 |
| new | 63.3 | 65.6 | 61.8-65.0 | 60.3-66.8 | 5.1 | 5.0 |

new - old: -8.4 ms (-11.8% of old's median), 95% interval -10.1 to -6.7 ms: faster

Note: the new binary's git commands differ from the ones noted from src/diff.rs; the floor uses the traced ones.

Note: the old binary runs other git commands: `git --no-pager -c core.quotepath=false status --porcelain=v1 -z --untracked-files=all --`; `git --no-pager -c core.quotepath=false diff --no-ext-diff --no-textconv --numstat --no-relative -z --no-renames HEAD --`.
