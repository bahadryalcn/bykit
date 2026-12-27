# First 16-prompt round on Bykit 0.4.37, 27 December 2026

This build of commit `8d13e9d` was not released. The
[numeric record](quick.json) has every task: Terra 6.1 at low effort, eight tasks,
once with Bykit and once without. All 16 answers were correct and no command failed.

| Eight tasks | Control | Bykit |
| --- | ---: | ---: |
| Total tokens including cache reads | 295,557 | 332,022 |
| Uncached input plus output | 51,641 | 45,454 |
| Wall time | 117.922 s | 149.049 s |
| Tool calls | 11 | 14 |

Total tokens came out 12.34% more with Bykit. It made one call more in each of three
tasks: count (19,701 tokens more), repair (15,988) and database (14,795). An extra
call costs about 15,000 tokens here, because the model reads its whole context again.

To make room for the names of the commands that Bykit replaces, the short guide for
host applications had lost the line that counts matches and the part of the SQL line
that shows a query. Commit `6d697ff` puts both back within the same byte limit. The
second round, on that build, is the one in the [release check](../../../../release-guard.md#v0437).
