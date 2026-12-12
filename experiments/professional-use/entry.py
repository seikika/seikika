"""Public neutral entry point for the prebuilt, isolated trial directory."""
from pathlib import Path
import os
import runpy

if __name__ == '__main__':
    base = Path(__file__).resolve().parent
    os.environ['VERIFY'] = str(base/'engine')
    try:
        runpy.run_path(str(base/'desk.py'), run_name='__main__')
    except Exception:
        raise SystemExit('Unavailable workflow. Report this attempt to the coordinator.') from None
