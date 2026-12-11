"""Use the Python interpreter recorded by atm-bd install."""

from pathlib import Path
from runpy import run_path

if __name__ == "__main__":
    bootstrap = Path(__file__).resolve().parents[3] / "atm_bd_bootstrap.py"
    run_path(str(bootstrap))["launch"]("review_impl.py", hook=False)
