import os
import sys

TIMEOUT_MS = 2500
try:
    python = open(".atm-bd/python").read().strip()
    os.execv(python, [python, "-m", "hexide_bd.task_start_hook", "task.assign"])
except (OSError, ValueError) as error:
    print(f"PHASE_CONFIG_INVALID: {error}; run atm-bd install again", file=sys.stderr)
    print('{"result":"not-applicable"}')
