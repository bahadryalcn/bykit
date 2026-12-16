# Model sessions with free tool choice

Each row uses the first correct JSON answer. All attempts count toward attempt tokens, including refusals. A dash indicates no qualifying answer. First refers to the first session attempt, not the first tool call. Net excludes cache reads once.

| Model | Task | Setup | First correct | Attempts | Attempt tokens | Total | Net | First input | Model calls | Seconds | Tool events |
|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| Sol 6.2 | Settings | Uninstalled | yes | 1 | 90453 | 90453 | 15988 | 29711 | 3 | 19.278 | 2× shell |
| Sol 6.2 | Settings | Installed | no | 3 | 91125 | – | – | – | – | – | – |
| Sol 6.2 | Settings | RTK | no | 2 | 59775 | – | – | – | – | – | – |
| Sol 6.2 | Settings | Short | no | 1 | 30018 | – | – | – | – | – | – |
| Sol 6.2 | Settings | SQL guide | no | 1 | 29983 | – | – | – | – | – | – |
| Opus 5.5 | Settings | Uninstalled | yes | 1 | 92907 | 92907 | 28695 | 43343 | 2 | 8.293 | 1× shell |
| Opus 5.5 | Settings | Installed | yes | 1 | 248440 | 248440 | 32231 | 43934 | 5 | 12.642 | 1× ToolSearch, 1× Bykit Find (no matches), 1× shell, 1× Bykit Json |
| Opus 5.5 | Settings | RTK | yes | 1 | 93207 | 93207 | 28768 | 43570 | 2 | 7.088 | 1× shell |
| Opus 5.5 | Settings | Short | yes | 1 | 94040 | 94040 | 29226 | 43945 | 2 | 8.807 | 1× Read |
| Opus 5.5 | Settings | SQL guide | yes | 1 | 93742 | 93742 | 29163 | 43710 | 2 | 10.351 | 1× shell |
| Neon 4 | Settings | Uninstalled | yes | 1 | 29984 | 29984 | 17990 | 14463 | 2 | 6.549 | 1× Read |
| Neon 4 | Settings | Installed | yes | 1 | 31383 | 31383 | 18883 | 14969 | 2 | 8.303 | 1× Read |
| Neon 4 | Settings | RTK | yes | 1 | 30566 | 30566 | 18293 | 14742 | 2 | 6.757 | 1× Read |
| Neon 4 | Settings | Short | yes | 1 | 30220 | 30220 | 18076 | 14613 | 2 | 7.923 | 1× Read |
| Neon 4 | Settings | SQL guide | yes | 1 | 30352 | 30352 | 18203 | 14618 | 2 | 9.418 | 1× Read |
| Sol 6.2 | Settlement | Uninstalled | no | 2 | 153324 | 123438 | 2838 | 29777 | 4 | 32.612 | 4× shell |
| Sol 6.2 | Settlement | Installed | yes | 1 | 158813 | 158813 | 33209 | 30259 | 5 | 33.933 | 1× shell, 3× bykit batch |
| Sol 6.2 | Settlement | RTK | yes | 1 | 123868 | 123868 | 18003 | 29792 | 4 | 32.345 | 4× shell |
| Sol 6.2 | Settlement | Short | yes | 1 | 124677 | 124677 | 32655 | 29928 | 4 | 31.645 | 3× shell |
| Sol 6.2 | Settlement | SQL guide | yes | 1 | 155691 | 155691 | 32136 | 29934 | 5 | 27.486 | 2× shell, 2× bykit sql |
| Opus 5.5 | Settlement | Uninstalled | yes | 1 | 195372 | 195372 | 32056 | 43078 | 4 | 15.836 | 3× shell |
| Opus 5.5 | Settlement | Installed | yes | 1 | 198515 | 198515 | 32500 | 44039 | 4 | 14.184 | 3× shell |
| Opus 5.5 | Settlement | RTK | yes | 1 | 246641 | 246641 | 31575 | 43307 | 5 | 15.73 | 4× shell |
| Opus 5.5 | Settlement | Short | yes | 1 | 199130 | 199130 | 32637 | 43762 | 4 | 18.044 | 3× shell |
| Opus 5.5 | Settlement | SQL guide | yes | 1 | 198118 | 198118 | 31986 | 43744 | 4 | 17.706 | 1× shell, 2× bykit CLI |
| Neon 4 | Settlement | Uninstalled | yes | 1 | 85945 | 85945 | 30063 | 14530 | 5 | 28.026 | 2× Read, 4× shell |
| Neon 4 | Settlement | Installed | yes | 1 | 111197 | 111197 | 34151 | 15029 | 6 | 37.153 | 1× Read bykit_batch schema, 1× Read bykit_sql schema, 2× bykit batch, 1× bykit sql (no such function: floor), 1× bykit sql |
| Neon 4 | Settlement | RTK | yes | 1 | 86060 | 86060 | 29758 | 14800 | 5 | 28.792 | 2× Read, 4× shell |
| Neon 4 | Settlement | Short | yes | 1 | 69544 | 69544 | 28221 | 14679 | 4 | 33.135 | 2× Read, 1× shell (failed), 1× shell |
| Neon 4 | Settlement | SQL guide | yes | 1 | 86088 | 86088 | 29211 | 14684 | 5 | 26.044 | 2× Read, 1× Read bykit_sql schema, 5× bykit sql |
