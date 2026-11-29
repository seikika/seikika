"""Expose the bisect_left implementation from the vendored CPython 3.12.0 module."""

from pathlib import Path
from runpy import run_path

locate = run_path(str(Path(__file__).with_name("upstream_bisect.py")))["bisect_left"]
