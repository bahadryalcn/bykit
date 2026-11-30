# Old bykit against new bykit

- environment: bykit old: bykit 0.2.5; bykit new: bykit 0.3.0; os: Windows 11; machine: AMD64; logical CPUs: 32; commit: 6ddb747 + uncommitted changes; rg: ripgrep 15.1.0-cursor5 (rev c3e3c2f7ec); git: git version 2.56.1.windows.1; python: 3.12.10; node: v24.22.1; browser: msedge.exe 158.0.4370.45
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 104 | 116 | 100.0-108 | 92.0-172 |
| new | 86.8 | 93.7 | 81.8-90.4 | 75.1-142 |
| floor: git diff --no-ext-diff --no-textconv --numstat --no-relative -z --no-renames HEAD -- | 58.8 | 62.0 | 56.7-60.0 | 54.0-89.2 |
| floor: git status --porcelain=v1 -z --untracked-files=all -- | 41.3 | 45.6 | 40.3-43.0 | 37.1-65.0 |
| floor: all 2 at once (the lowest time for running these commands) | 63.8 | 72.3 | 61.8-67.2 | 57.1-80.2 |
| floor: git diff --stat | 57.5 | 61.4 | 55.2-60.5 | 51.0-74.0 |

new - old: -15.9 ms (-15.3% of old's median), 95% interval -24.1 to -13.3 ms: faster

#### find useTranslation --all (large workspace)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 50.5 | 57.7 | 49.0-51.8 | 44.4-66.1 |
| new | 48.3 | 53.1 | 46.0-49.6 | 42.2-63.8 |

new - old: -2.3 ms (-4.5% of old's median), 95% interval -3.6 to -0.6 ms: faster

#### page URL (cold: one browser per call)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 1,167 | 1,224 | 1,104-1,206 | 1,033-1,281 |
| new | 674 | 704 | 663-693 | 637-761 |

new - old: -478.8 ms (-41.0% of old's median), 95% interval -507.5 to -459.9 ms: faster

#### shot URL (cold: one browser per call)

**Windows 11, bare metal**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 1,406 | 1,482 | 1,338-1,462 | 1,231-1,603 |
| new | 935 | 993 | 905-974 | 860-1,096 |

new - old: -466.9 ms (-33.2% of old's median), 95% interval -501.5 to -405.2 ms: faster

#### page --session, warm, no --click

**Windows 11, bare metal**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 29.5 | 36.2 | 26.1-32.7 | 22.4-39.4 |
| new | 29.6 | 34.7 | 25.4-32.8 | 21.0-42.6 |

new - old: -1.1 ms (-3.8% of old's median), 95% interval -1.6 to +3.7 ms: no clear difference (the interval includes 0)

#### page --session, warm, with --click

**Windows 11, bare metal**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 92.7 | 107 | 81.6-94.3 | 75.0-136 |
| new | 91.1 | 107 | 78.6-94.5 | 74.4-122 |

new - old: -0.7 ms (-0.8% of old's median), 95% interval -8.5 to +1.8 ms: no clear difference (the interval includes 0)
