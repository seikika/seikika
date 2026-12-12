"""Reuse the strict decision grader. A malformed or incomplete panel cannot win."""
from pathlib import Path
import json
import runpy
import sys

score = runpy.run_path(str(Path(__file__).resolve().parents[1]/'product-handoff/grade.py'))['score']

if __name__ == '__main__':
    expected = json.loads(Path('oracle.json').read_bytes())[sys.argv[1]]
    target = Path(sys.argv[2])
    print(json.dumps(score(expected, target.read_bytes() if target.is_file() else b"")))
