# Old bykit against new bykit

- environment: bykit old: bykit 0.4.2; bykit new: bykit 0.4.3; os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; commit: 372f59e; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; process accounting: wait4 and sampled descendants; browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 12.0 | 13.5 | 11.9-12.2 | 10.9-13.8 | 18.3 | 111.1 |
| new | 12.0 | 12.7 | 11.8-12.3 | 10.7-13.3 | 18.3 | 111.1 |
| floor: git ls-files -t -z --others --unmerged --exclude-standard --full-name -- :/ | 6.0 | 6.7 | 5.9-6.3 | 5.6-8.1 | — | — |
| floor: git diff --no-color --no-ext-diff --no-textconv --no-relative --find-renames --raw --numstat -z HEAD -- | 9.3 | 10.1 | 9.1-9.8 | 8.7-11.0 | — | — |
| floor: all 2 at once (the lowest time for running these commands) | 9.9 | 10.6 | 9.5-10.2 | 9.1-11.2 | — | — |
| floor: git diff --stat | 8.3 | 9.0 | 8.1-8.6 | 7.7-9.6 | — | — |

new - old: -0.1 ms (-0.7% of old's median), 95% interval -0.3 to +0.2 ms: no clear difference (the interval includes 0)

#### find useTranslation --all (large workspace)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 10.4 | 11.2 | 10.2-10.8 | 9.6-39.5 | 52.0 | 111.1 |
| new | 10.4 | 11.0 | 10.1-10.8 | 9.6-12.6 | 52.0 | 111.1 |

new - old: -0.1 ms (-0.8% of old's median), 95% interval -0.4 to +0.4 ms: no clear difference (the interval includes 0)

#### page URL (cold: one browser per call)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 279 | 371 | 275-284 | 264-936 | 892 | 212.4 |
| new | 280 | 384 | 273-284 | 258-664 | 885 | 212.7 |

new - old: +0.6 ms (+0.2% of old's median), 95% interval -2.5 to +7.6 ms: no clear difference (the interval includes 0)

#### shot URL (cold: one browser per call)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 429 | 452 | 363-440 | 295-468 | 1,207 | 215.5 |
| new | 427 | 459 | 360-442 | 308-488 | 1,209 | 215.6 |

new - old: +4.3 ms (+1.0% of old's median), 95% interval -2.7 to +14.2 ms: no clear difference (the interval includes 0)

#### page --session, warm, no --click

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 12.6 | 13.1 | 12.4-12.9 | 11.5-13.8 | 8.6 | 111.1 |
| new | 12.4 | 13.0 | 12.2-12.8 | 11.6-13.7 | 8.4 | 111.1 |

new - old: -0.2 ms (-1.3% of old's median), 95% interval -0.4 to +0.1 ms: no clear difference (the interval includes 0)

#### page --session, warm, with --click

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 68.0 | 71.7 | 67.6-70.7 | 67.3-72.0 | 9.3 | 111.1 |
| new | 67.9 | 71.7 | 67.6-70.5 | 67.4-71.9 | 9.2 | 111.1 |

new - old: +0.1 ms (+0.2% of old's median), 95% interval -0.4 to +0.5 ms: no clear difference (the interval includes 0)
