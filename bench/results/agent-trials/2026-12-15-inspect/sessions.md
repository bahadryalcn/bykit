# Fixed tasks with free tool choice

The six uninstalled sessions come from the [original trial](../2026-12-15-choice/sessions.md). Only the candidate sessions are new. Cache state and host context may differ between runs.

One attempt per cell. Totals include cache reads. Net subtracts cache reads once. Failures retain their full cost. Only compare correct pairs.

| Task | Model | Setup | Correct | Total | Cache reads | Net | Model calls | Discovery | Seconds | Tool events |
|---|---|---|---|---:|---:|---:|---:|---:|---:|---|
| Fees | gpt-6.1-terra | uninstalled | yes | 57856 | 28634 | 29222 | 2 | 0 | 15.722 | shell |
| Fees | gpt-6.1-terra | candidate | yes | 58099 | 42466 | 15633 | 2 | 0 | 14.431 | shell |
| Fees | claude-sonnet-5-5 | uninstalled | yes | 91632 | 43707 | 47925 | 2 | 0 | 4.299 | Read |
| Fees | claude-sonnet-5-5 | candidate | yes | 92625 | 65621 | 27004 | 2 | 0 | 5.067 | Read |
| Fees | gemini-4-hydrogen-medium | uninstalled | yes | 31270 | 12709 | 18561 | 2 | 0 | 5.305 | Read |
| Fees | gemini-4-hydrogen-medium | candidate | yes | 31633 | 12853 | 18780 | 2 | 0 | 4.032 | Read |
| Settlement | gpt-6.1-terra | uninstalled | yes | 148579 | 117671 | 30908 | 5 | 0 | 28.174 | shell, shell, shell (failed), shell |
| Settlement | gpt-6.1-terra | candidate | yes | 118843 | 111806 | 7037 | 4 | 0 | 27.306 | shell, shell (failed), shell |
| Settlement | claude-sonnet-5-5 | uninstalled | yes | 147475 | 115374 | 32101 | 3 | 0 | 11.78 | shell, shell |
| Settlement | claude-sonnet-5-5 | candidate | yes | 201108 | 167933 | 33175 | 4 | 1 | 11.446 | ToolSearch, bykit CLI, bykit CLI |
| Settlement | gemini-4-hydrogen-medium | uninstalled | yes | 86698 | 57620 | 29078 | 5 | 0 | 18.443 | Read, Read, shell (failed), shell (failed), shell, shell |
| Settlement | gemini-4-hydrogen-medium | candidate | yes | 69312 | 42668 | 26644 | 4 | 0 | 16.254 | Read, Read, bykit CLI (failed), bykit CLI, bykit CLI, bykit CLI, bykit CLI |

## Candidate minus uninstalled

Positive values mean more tokens, calls or time. First cache is the difference in cache reads on the first model request. Net includes cache writes.

| Task | Model | Total | Net | First cache | Model calls | Seconds |
|---|---|---:|---:|---:|---:|---:|
| Fees | gpt-6.1-terra | +243 | -13589 | +13696 | +0 | -1.291 |
| Fees | claude-sonnet-5-5 | +993 | -20921 | +21443 | +0 | +0.768 |
| Fees | gemini-4-hydrogen-medium | +363 | +219 | +0 | +0 | -1.273 |
| Settlement | gpt-6.1-terra | -29736 | -23871 | +23680 | -1 | -0.868 |
| Settlement | claude-sonnet-5-5 | +53633 | +1074 | +0 | +1 | -0.334 |
| Settlement | gemini-4-hydrogen-medium | -17386 | -2434 | +0 | -1 | -2.189 |

## All attempts across the three setups

Totals include failures. First cache counts only cache reads on each session's first request. Provider tokenizers and cache state differ. These sums cannot establish billing savings.

| Setup | Correct | Total | Net | First cache | Model calls | Summed seconds | Input | Output |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Uninstalled | 6/6 | 563510 | 187795 | 21443 | 19 | 83.723 | 559745 | 3765 |
| Previous candidate | 6/6 | 568411 | 162875 | 42886 | 18 | 78.747 | 565108 | 3303 |
| New candidate | 6/6 | 571620 | 128273 | 80262 | 18 | 78.536 | 568125 | 3495 |
