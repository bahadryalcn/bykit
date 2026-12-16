# Fixed tasks with free tool choice

One attempt per cell. Totals include cache reads. Net subtracts cache reads once. Failures retain their full cost. Only compare correct pairs.

| Task | Model | Setup | Correct | Total | Cache reads | Net | Model calls | Discovery | Seconds | Tool events |
|---|---|---|---|---:|---:|---:|---:|---:|---:|---|
| Fees | gpt-6.1-terra | uninstalled | yes | 57856 | 28634 | 29222 | 2 | 0 | 15.722 | shell |
| Fees | gpt-6.1-terra | candidate | yes | 58134 | 28769 | 29365 | 2 | 0 | 15.535 | shell |
| Fees | claude-sonnet-5-5 | uninstalled | yes | 91632 | 43707 | 47925 | 2 | 0 | 4.299 | Read |
| Fees | claude-sonnet-5-5 | candidate | yes | 91453 | 65570 | 25883 | 2 | 0 | 3.962 | Read |
| Fees | gemini-4-hydrogen-medium | uninstalled | yes | 31270 | 12709 | 18561 | 2 | 0 | 5.305 | Read |
| Fees | gemini-4-hydrogen-medium | candidate | yes | 31631 | 12852 | 18779 | 2 | 0 | 4.47 | Read |
| Settlement | gpt-6.1-terra | uninstalled | yes | 148579 | 117671 | 30908 | 5 | 0 | 28.174 | shell, shell, shell (failed), shell |
| Settlement | gpt-6.1-terra | candidate | yes | 119069 | 88188 | 30881 | 4 | 0 | 28.781 | shell, shell (failed), shell |
| Settlement | claude-sonnet-5-5 | uninstalled | yes | 147475 | 115374 | 32101 | 3 | 0 | 11.78 | shell, shell |
| Settlement | claude-sonnet-5-5 | candidate | yes | 199502 | 167372 | 32130 | 4 | 0 | 10.461 | bykit CLI, bykit CLI, bykit CLI |
| Settlement | gemini-4-hydrogen-medium | uninstalled | yes | 86698 | 57620 | 29078 | 5 | 0 | 18.443 | Read, Read, shell (failed), shell (failed), shell, shell |
| Settlement | gemini-4-hydrogen-medium | candidate | yes | 68622 | 42785 | 25837 | 4 | 0 | 15.538 | Read, Read, bykit CLI, bykit CLI, bykit CLI, bykit CLI |

## Candidate minus uninstalled

Positive values mean more tokens, calls or time. First cache is the difference in cache reads on the first model request. Net includes cache writes.

| Task | Model | Total | Net | First cache | Model calls | Seconds |
|---|---|---:|---:|---:|---:|---:|
| Fees | gpt-6.1-terra | +278 | +143 | +0 | +0 | -0.187 |
| Fees | claude-sonnet-5-5 | -179 | -22042 | +21443 | +0 | -0.337 |
| Fees | gemini-4-hydrogen-medium | +361 | +218 | +0 | +0 | -0.835 |
| Settlement | gpt-6.1-terra | -29510 | -27 | +0 | -1 | +0.607 |
| Settlement | claude-sonnet-5-5 | +52027 | +29 | +0 | +1 | -1.319 |
| Settlement | gemini-4-hydrogen-medium | -18076 | -3241 | +0 | -1 | -2.905 |
