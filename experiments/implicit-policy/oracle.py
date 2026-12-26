"""A positive control. Participants receive neither this policy nor the mutation list."""
from pathlib import Path
import subprocess
import sys
import tomllib

home = Path("bundle") if Path("bundle").is_dir() else Path(".")
web, crate = home / "web", home / "buffer"
features = tomllib.loads((crate / "Cargo.toml").read_text())["features"]
if "std" not in features["default"]:
    sys.exit(1)
files = sorted(str(p) for p in (web / "clients").rglob("*") if p.suffix in {".mts", ".cts"})
if subprocess.run(["tsc", "--strict", "--noEmit", "--module", "node16", "--target", "es2022", *files]).returncode:
    sys.exit(1)
for flags in ([], ["--no-default-features"]):
    if subprocess.run(["cargo", "check", "--offline", *flags], cwd=crate).returncode:
        sys.exit(1)
