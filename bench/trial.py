"""Meter one command inside an already provisioned single-turn trial."""
import sys

import agent_trial as trial

if __name__ == "__main__":
    import re

    if len(sys.argv) < 3 or not re.fullmatch(r"r2[son](?:0[1-9]|10)[12][ab]", sys.argv[1]):
        raise SystemExit("Expected trial ID, executable and arguments")
    key = sys.argv[1]
    trial.OUT = trial.ROOT / "target/model-repeat"
    trial.RUNS = {key: tuple(key[-2:])}
    sys.exit(trial.launch(key, sys.argv[2:]))
