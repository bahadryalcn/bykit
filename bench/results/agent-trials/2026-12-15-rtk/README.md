# RTK installation trial on Windows, 15 December 2026

This extends the [installation trial](../2026-12-15-install/README.md) with [RTK 1.3.0](https://github.com/rtk-ai/rtk/releases/tag/v1.3.0), matching the version in the Windows CLI matrix. We reused the same day's baseline and Bykit observations. Only the RTK sessions were new. [Recorded attempts](runs.json) include the exact prompts, final answers and numeric usage records.

## Results

The order in grouped columns is baseline / Bykit / RTK. Each cell represents one successful session. The percentage compares the RTK installation with the baseline. Model calls include follow-ups after tool use.

| Model | Task | Baseline total | Bykit total | RTK total | RTK change | Excluding cache reads | Model calls |
|---|---|---:|---:|---:|---:|---:|---:|
| Opus 5.5 | Fees | 92907 | 248440 | 93207 | +0.32% | 28695 / 32231 / 28768 | 2 / 5 / 2 |
| Neon 4 | Fees | 29984 | 31383 | 30566 | +1.94% | 17990 / 18883 / 18293 | 2 / 2 / 2 |
| Sol 6.2 | Settlement | 123438 | 158813 | 123868 | +0.35% | 2838 / 33209 / 18003 | 4 / 5 / 4 |
| Opus 5.5 | Settlement | 195372 | 198515 | 246641 | +26.24% | 32056 / 32500 / 31575 | 4 / 4 / 5 |
| Neon 4 | Settlement | 85945 | 111197 | 86060 | +0.13% | 30063 / 34151 / 29758 | 5 / 6 / 5 |

The Sol fee lookup was refused twice with RTK installed. Neither refusal was scored as a saving. The baseline Sol settlement run was a successful retry with high cache reuse.

## Was RTK used?

- Opus ran two RTK commands during the fee lookup and four during settlement. RTK's local history estimated 244 input and 244 output tokens for the first set, then 504 and 416 for the second. Both directory listings shrank. The two file reads were unchanged. Three Python commands passed through. Settlement took five model calls compared with four in the baseline. The extra call and cached context are included in the total.
- Sol startup contained the RTK.md reference. Its successful task used PowerShell and Python. Neon used native reads and shell commands. We found no matching RTK command records for either provider. Their rows represent an installed configuration. No filtering effect can be attributed to RTK in those rows.
- Three Bykit sessions called its tools. Opus settlement and Neon fees used other tools. Tool installation and actual tool use are separate observations.

## Controls and limits

Bykit binaries, global instructions, skills, hooks, shell alias and MCP registrations were removed from discovery for the RTK arm. We used RTK's global Codex, Claude and Antigravity integrations, including the Antigravity provider plugin directory. The test did not force a tool or name it in the task. The fixture hashes and prompts matched the earlier trial. The T3 workspace remained the parent project. The RTK setup was temporary and Bykit was restored after measurement.

The per-call arrays in `nativeRows` list input including cached tokens, cache hits, cache writes and output. Sums matched T3 totals. Provider totals add all input and output across the session. Excluding cache reads subtracts cache hits once. Neither figure is a price. Order, model choices and cache reuse varied. These small tasks cannot establish a general ranking.

The [CLI benchmark](../../../compare.py) counts the written command and returned text with a local tokenizer. It does not count repeated context or model reasoning. For instance, the Windows 80-hit search measured 8 + 1402 tokens for Bykit and 8 + 2026 for RTK. This is a result for a specific command and output check. It cannot predict the provider total of a complete task.
