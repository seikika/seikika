#!/usr/bin/env python3
"""Compatibility entry point for callers of the original portable applicator."""

import os
import sys
from pathlib import Path

if __name__ == "__main__":
    cli = Path(__file__).resolve().parent / "release" / "apply.ts"
    os.execvp("node", ["node", str(cli), *sys.argv[1:]])
