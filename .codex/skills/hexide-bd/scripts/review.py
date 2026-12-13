"""Run hexide_bd/review_impl.py under the Python interpreter recorded by atm-bd install.

The installed skill has no repo copy of atm_bd_bootstrap.py (hxd-r0v6), so the
implementation is found through the hexide_bd package of the recorded interpreter.
"""

import os
import sys
from pathlib import Path

RUN = (
    "import os, runpy, sys, hexide_bd; "
    "p = os.path.join(os.path.dirname(hexide_bd.__file__), 'review_impl.py'); "
    "sys.argv[0] = p; sys.path.insert(0, os.path.dirname(p)); "
    "runpy.run_path(p, run_name='__main__')"
)

if __name__ == "__main__":
    recorded = Path.cwd() / ".atm-bd" / "python"
    interpreter = (
        recorded.read_text(encoding="utf-8").strip() if recorded.is_file() else ""
    )
    if not os.path.isabs(interpreter) or not os.access(interpreter, os.X_OK):
        raise SystemExit(
            f"PHASE_CONFIG_INVALID: {recorded} has no runnable interpreter; "
            "remedy: run `atm-bd install` from the environment that has atm-bd."
        )
    os.execv(interpreter, [interpreter, "-c", RUN, *sys.argv[1:]])
