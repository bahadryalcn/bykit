# Fixed tasks with free tool choice

The six uninstalled sessions come from the [original trial](../2026-12-15-choice/sessions.md). Only the candidate sessions are new. Cache state and host context may differ between runs.

One attempt per cell. Totals include cache reads. Net subtracts cache reads once. Failures retain their full cost. Only compare correct pairs.

| Task | Model | Setup | Correct | Total | Cache reads | Net | Model calls | Discovery | Seconds | Tool events |
|---|---|---|---|---:|---:|---:|---:|---:|---:|---|
| Fees | gpt-6.1-terra | uninstalled | yes | 57856 | 28634 | 29222 | 2 | 0 | 15.722 | shell |
| Fees | gpt-6.1-terra | candidate | yes | 58129 | 28801 | 29328 | 2 | 0 | 13.628 | shell |
| Fees | claude-sonnet-5-5 | uninstalled | yes | 91632 | 43707 | 47925 | 2 | 0 | 4.299 | Read |
| Fees | claude-sonnet-5-5 | candidate | yes | 92702 | 44242 | 48460 | 2 | 0 | 4.459 | Read |
| Fees | gemini-4-hydrogen-medium | uninstalled | yes | 31270 | 12709 | 18561 | 2 | 0 | 5.305 | Read |
| Fees | gemini-4-hydrogen-medium | candidate | yes | 31520 | 12850 | 18670 | 2 | 0 | 5.133 | Read |
| Settlement | gpt-6.1-terra | uninstalled | yes | 148579 | 117671 | 30908 | 5 | 0 | 28.174 | shell, shell, shell (failed), shell |
| Settlement | gpt-6.1-terra | candidate | yes | 148443 | 117956 | 30487 | 5 | 1 | 23.062 | shell, bykit sql, bykit sql |
| Settlement | claude-sonnet-5-5 | uninstalled | yes | 147475 | 115374 | 32101 | 3 | 0 | 11.78 | shell, shell |
| Settlement | claude-sonnet-5-5 | candidate | yes | 201041 | 169286 | 31755 | 4 | 0 | 13.06 | Read, Read, bykit CLI, bykit CLI, bykit CLI |
| Settlement | gemini-4-hydrogen-medium | uninstalled | yes | 86698 | 57620 | 29078 | 5 | 0 | 18.443 | Read, Read, shell (failed), shell (failed), shell, shell |
| Settlement | gemini-4-hydrogen-medium | candidate | yes | 51599 | 28233 | 23366 | 3 | 0 | 14.688 | Read, Read, bykit CLI, bykit CLI |

## Candidate minus uninstalled

Positive values mean more tokens, calls or time. First cache is the difference in cache reads on the first model request. Net includes cache writes.

| Task | Model | Total | Net | First cache | Model calls | Seconds |
|---|---|---:|---:|---:|---:|---:|
| Fees | gpt-6.1-terra | +273 | +106 | +0 | +0 | -2.094 |
| Fees | claude-sonnet-5-5 | +1070 | +535 | +0 | +0 | +0.160 |
| Fees | gemini-4-hydrogen-medium | +250 | +109 | +0 | +0 | -0.172 |
| Settlement | gpt-6.1-terra | -136 | -421 | +0 | +0 | -5.112 |
| Settlement | claude-sonnet-5-5 | +53566 | -346 | +0 | +1 | +1.280 |
| Settlement | gemini-4-hydrogen-medium | -35099 | -5712 | +0 | -2 | -3.755 |

## All attempts across the three setups

Totals include failures. First cache counts only cache reads on each session's first request. Provider tokenizers and cache state differ. These sums cannot establish billing savings.

| Setup | Correct | Total | Net | First cache | Model calls | Summed seconds | Input | Output |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Uninstalled | 6/6 | 563510 | 187795 | 21443 | 19 | 83.723 | 559745 | 3765 |
| Previous candidate | 6/6 | 568411 | 162875 | 42886 | 18 | 78.747 | 565108 | 3303 |
| New candidate | 6/6 | 583434 | 182066 | 21443 | 18 | 74.030 | 579928 | 3506 |
