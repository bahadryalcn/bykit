# Old bykit against new bykit

- environment: bykit old: bykit 0.2.5; bykit new: bykit 0.3.0; os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; commit: 6ddb747 + uncommitted changes; rg: ripgrep 15.1.0 (rev af60c2de9d); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; browser: chromium-bench Chromium 156.0.8078.114 built on Debian GNU/Linux 13 (trixie)
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 13.3 | 19.3 | 13.1-18.7 | 12.7-19.4 |
| new | 18.0 | 19.4 | 13.2-18.7 | 12.7-20.8 |
| floor: git status --porcelain=v1 -z --untracked-files=all -- | 10.4 | 12.1 | 9.6-11.3 | 8.5-13.3 |
| floor: git diff --no-ext-diff --no-textconv --numstat --no-relative -z --no-renames HEAD -- | 10.2 | 11.4 | 9.3-10.8 | 8.8-14.7 |
| floor: all 2 at once (the lowest time for running these commands) | 11.5 | 12.6 | 10.3-11.8 | 9.2-13.7 |
| floor: git diff --stat | 9.5 | 10.8 | 9.0-10.3 | 8.3-11.4 |

new - old: +1.0 ms (+7.2% of old's median), 95% interval -0.0 to +4.8 ms: no clear difference (the interval includes 0)

#### find useTranslation --all (large workspace)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 16.8 | 18.3 | 16.0-17.8 | 13.8-20.0 |
| new | 17.5 | 19.2 | 16.6-18.6 | 15.7-20.5 |

new - old: +1.1 ms (+6.5% of old's median), 95% interval -0.2 to +2.0 ms: no clear difference (the interval includes 0)

#### page URL (cold: one browser per call)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 332 | 364 | 324-344 | 310-377 |
| new | 332 | 355 | 320-348 | 306-370 |

new - old: -6.3 ms (-1.9% of old's median), 95% interval -16.7 to +4.9 ms: no clear difference (the interval includes 0)

#### shot URL (cold: one browser per call)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 385 | 403 | 367-399 | 345-427 |
| new | 379 | 409 | 364-393 | 340-444 |

new - old: -6.5 ms (-1.7% of old's median), 95% interval -14.3 to +11.7 ms: no clear difference (the interval includes 0)

#### page --session, warm, no --click

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 13.0 | 14.5 | 11.7-14.2 | 10.7-19.0 |
| new | 13.0 | 14.5 | 12.0-13.7 | 10.8-16.0 |

new - old: +0.2 ms (+1.8% of old's median), 95% interval -0.9 to +1.0 ms: no clear difference (the interval includes 0)

#### page --session, warm, with --click

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms |
|---|---:|---:|---:|---:|
| old | 71.1 | 72.2 | 68.4-71.8 | 67.9-75.4 |
| new | 71.2 | 72.0 | 68.0-71.8 | 67.6-72.8 |

new - old: -0.0 ms (-0.0% of old's median), 95% interval -1.0 to +1.0 ms: no clear difference (the interval includes 0)
