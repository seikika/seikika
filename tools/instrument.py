#!/usr/bin/env python3
"""Cargo workspace wrapper. Leave third-party dependencies uninstrumented."""

import os
import sys

os.execvp(sys.argv[1], [*sys.argv[1:], "-C", "instrument-coverage"])
