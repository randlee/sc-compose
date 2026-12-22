from pathlib import Path
import runpy
import sys

if __name__ == "__main__":
    runpy.run_path(
        str(Path(__file__).resolve().parents[2] / "hexide-bd-lite/scripts/bootstrap.py")
    )["launch"]("hexide_bd.review_impl", "hexide-bd-lite", "review", sys.argv[1:])
