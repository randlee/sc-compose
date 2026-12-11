import json
import os
import sys

TIMEOUT_MS = 2500
CRON_TIMEOUT_MS = 30000

try:
    python = open(".atm-bd/python").read().strip()
    os.execv(python, [python, "-m", "hexide_bd.simple_cron"])
except (OSError, ValueError) as error:
    reason = f"exec .atm-bd/python: {error}; run atm-bd install again"
    print(f"PHASE_CONFIG_INVALID step=bootstrap: {reason}", file=sys.stderr)
    if json.loads(sys.stdin.read() or "{}").get("hook") != "cron.stop":
        sys.exit(1)  # a failed tick: ATM logs the run, no silent pass-through
    print('{"stop": false}')
