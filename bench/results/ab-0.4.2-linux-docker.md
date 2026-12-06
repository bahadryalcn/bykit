# Old bykit against new bykit

- environment: bykit old: bykit 0.4.1; bykit new: bykit 0.4.2; os: Debian GNU/Linux 13 (trixie), kernel 6.18.33.2-microsoft-standard-WSL2; machine: x86_64; logical CPUs: 32; commit: f55b230; rg: ripgrep 16.0.0 (rev 669cb4c755); git: git version 2.47.3; python: 3.13.5; node: v24.22.1; process accounting: wait4 and sampled descendants; browser: chromium-bench Chromium 156.0.8078.129 built on Debian GNU/Linux 13 (trixie)
- 30 timed runs per binary after 3 warmups; the two alternate and swap which goes first
- p90 = 90th percentile; middle half = from the 25th to the 75th percentile; new - old = median of the per-round differences, with a 95% bootstrap interval

#### diff (60 changed files, large workspace)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: MISMATCH in 30 of 60 runs: old differs from the first new run: stdout `-src/features/badge0/ Table107.tsx +2 -1, Table11.tsx +4 -3, Table119.tsx +5 -4, Table23.tsx +4 -3, Table35.tsx +2 -1` / `-src/features/badge0/ Table47.tsx +3 -2, Table59.tsx +2 -1, Table71.tsx +3 -2, Table83.tsx +3 -2, Table95.tsx +5 -4`.

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 12.7 | 13.0 | 12.5-12.8 | 12.4-13.3 | 19.7 | 111.1 |
| new | 10.7 | 11.8 | 10.6-11.1 | 10.5-12.2 | 16.9 | 111.1 |
| floor: git diff --no-color --no-ext-diff --no-textconv --no-relative --find-renames --raw --numstat -z HEAD -- | 8.5 | 8.9 | 8.3-8.8 | 8.0-9.4 | — | — |
| floor: git ls-files -t -z --others --unmerged --exclude-standard --full-name -- :/ | 5.6 | 6.1 | 5.4-5.9 | 5.2-7.4 | — | — |
| floor: all 2 at once (the lowest time for running these commands) | 8.6 | 9.1 | 8.4-8.9 | 8.1-9.7 | — | — |
| floor: git diff --stat | 7.5 | 8.2 | 7.4-7.8 | 7.2-8.7 | — | — |

new - old: -1.9 ms (-15.3% of old's median), 95% interval -2.0 to -1.8 ms: faster

#### find useTranslation --all (large workspace)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: MISMATCH in 30 of 60 runs: old differs from the first new run: stdout `-1600 matches in 800 files, ~97,700 chars` / `+1600 matches in 800 files, ~100,900 chars`.

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 11.9 | 14.2 | 10.0-13.5 | 9.1-15.7 | 53.5 | 111.1 |
| new | 12.5 | 14.8 | 11.3-14.1 | 9.2-15.9 | 55.1 | 111.1 |

new - old: +0.4 ms (+3.3% of old's median), 95% interval +0.3 to +1.0 ms: slower

#### page URL (cold: one browser per call)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 274 | 388 | 269-291 | 244-397 | 883 | 212.6 |
| new | 275 | 375 | 267-283 | 252-396 | 883 | 212.9 |

new - old: -0.7 ms (-0.3% of old's median), 95% interval -9.6 to +3.8 ms: no clear difference (the interval includes 0)

#### shot URL (cold: one browser per call)

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical byte for byte (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 325 | 443 | 316-394 | 293-455 | 1,076 | 215.1 |
| new | 333 | 440 | 320-405 | 303-467 | 1,088 | 215.3 |

new - old: +6.6 ms (+2.0% of old's median), 95% interval -6.1 to +13.8 ms: no clear difference (the interval includes 0)

#### page --session, warm, no --click

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 12.9 | 14.0 | 12.4-13.7 | 11.4-15.0 | 8.9 | 111.1 |
| new | 13.0 | 13.8 | 12.5-13.4 | 11.2-14.3 | 8.8 | 111.1 |

new - old: -0.1 ms (-0.7% of old's median), 95% interval -0.7 to +0.2 ms: no clear difference (the interval includes 0)

#### page --session, warm, with --click

**Linux x86_64 in Docker (WSL2 VM on a Windows 11 host), not bare metal. Compare arms within this table only, never with the Windows rows.**

Output: identical after normalising the session name/state folder (60 runs, all exit 0).

| | median ms | p90 ms | middle half ms | min-max ms | CPU ms | peak MB |
|---|---:|---:|---:|---:|---:|---:|
| old | 68.1 | 72.0 | 67.8-71.3 | 67.5-75.2 | 9.4 | 111.1 |
| new | 67.9 | 71.5 | 67.8-68.2 | 67.2-74.6 | 9.1 | 111.1 |

new - old: -0.2 ms (-0.2% of old's median), 95% interval -0.9 to +0.1 ms: no clear difference (the interval includes 0)

Note: the new binary's git commands differ from the ones noted from src/diff.rs; the floor uses the traced ones.

Note: the old binary runs other git commands: `git --no-pager -c core.quotepath=false status --porcelain=v1 -z --untracked-files=all --`; `git --no-pager -c core.quotepath=false diff --no-ext-diff --no-textconv --numstat --no-relative -z --no-renames HEAD --`.
