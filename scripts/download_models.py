"""Explicit verified offline model setup; no automatic build-time downloads."""
from pathlib import Path
import runpy
if __name__ == "__main__":
    runpy.run_path(str(Path(__file__).with_name("fetch_test_model.py")), run_name="__main__")
