#!/usr/bin/env python3
"""Print the registered order: six blocks, each with all four cases once, shuffled with a fixed seed."""

import itertools
import random

CASES = list(itertools.product(("seikika", "backstage"), ("files", "plain")))
shuffled = random.Random(20261227)
runs = [case for _ in range(6) for case in shuffled.sample(CASES, 4)]
for number, (product, start) in enumerate(runs, 1):
    print(f"r{number:02}\t{product}\t{start}")
