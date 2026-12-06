# Old bykit against new bykit

- environment: bykit old: bykit 0.4.0; bykit new: bykit 0.4.1; os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; commit: 6b6a9b9 + bench changes; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 13.8 | 18.8 | 13.2-18.5 | 12.9-19.0 | 24.4 | 110.8 |
| new | 13.5 | 18.6 | 13.0-18.2 | 12.8-18.9 | 24.3 | 110.8 |
| floor: git status --porcelain=v1 -z --untracked-files=all -- | 9.8 | 10.7 | 9.3-10.3 | 8.7-11.2 | — | — |
| floor: git diff --no-ext-diff --no-textconv --numstat --no-relative -z --no-renames HEAD -- | 9.6 | 11.0 | 9.1-10.1 | 8.7-11.2 | — | — |
| floor: all 2 at once (the lowest time for running these commands) | 10.7 | 12.1 | 9.9-11.4 | 9.0-13.6 | — | — |
| floor: git diff --stat | 9.0 | 10.2 | 8.8-9.5 | 8.1-11.3 | — | — |

new - old: -0.2 ms (-1.1% of old's median), 95% interval -4.9 to +0.3 ms: no clear difference (the interval includes 0)

#### find useTranslation --all (large workspace)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 11.0 | 12.0 | 10.6-11.6 | 10.0-12.4 | 55.9 | 110.8 |
| new | 11.2 | 12.3 | 10.9-11.9 | 10.1-12.8 | 57.4 | 110.8 |

new - old: +0.3 ms (+3.0% of old's median), 95% interval -0.1 to +0.5 ms: no clear difference (the interval includes 0)

#### page URL (cold: one browser per call)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 311 | 423 | 303-324 | 279-433 | 493 | 210.8 |
| new | 310 | 423 | 305-333 | 295-468 | 499 | 210.4 |

new - old: +0.7 ms (+0.2% of old's median), 95% interval -5.5 to +6.8 ms: no clear difference (the interval includes 0)

#### shot URL (cold: one browser per call)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 353 | 376 | 347-360 | 339-800 | 520 | 215.5 |
| new | 356 | 390 | 349-371 | 339-880 | 535 | 215.9 |

new - old: +5.1 ms (+1.4% of old's median), 95% interval -2.8 to +14.6 ms: no clear difference (the interval includes 0)

#### page --session, warm, no --click

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 14.0 | 15.3 | 13.4-14.4 | 12.9-15.8 | 9.5 | 110.8 |
| new | 14.1 | 15.0 | 13.4-14.7 | 12.2-15.8 | 9.4 | 110.8 |

new - old: +0.1 ms (+0.4% of old's median), 95% interval -0.5 to +0.5 ms: no clear difference (the interval includes 0)

#### page --session, warm, with --click

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 72.1 | 75.6 | 71.9-72.4 | 68.1-76.2 | 10.5 | 110.8 |
| new | 72.1 | 75.6 | 71.7-72.3 | 70.9-79.8 | 10.8 | 110.8 |

new - old: -0.3 ms (-0.4% of old's median), 95% interval -0.4 to +0.3 ms: no clear difference (the interval includes 0)
