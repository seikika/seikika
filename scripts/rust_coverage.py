#!/usr/bin/env python3
"""Run llvm-cov on the secret-backend unit tests and emit one crate record.

`cargo test` with `-C instrument-coverage` and `llvm-cov export -format=lcov`
still run on their own. This script is the fitting that sums that LCOV onto
the `seikika-secrets` crate. `llvm-cov` comes from the `llvm-tools` rustup
component pinned in `rust-toolchain.toml` (Rust 1.97.0). Remote secret
backends are not in this job: it passes `--no-default-features`.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from line_coverage import coverage_records, rust_source

ROOT = Path(__file__).resolve().parents[1]


def llvm_tool(name: str) -> Path:
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    verbose = subprocess.check_output(["rustc", "-vV"], text=True)
    host = next(
        line.split(":", 1)[1].strip()
        for line in verbose.splitlines()
        if line.startswith("host:")
    )
    path = Path(sysroot) / "lib" / "rustlib" / host / "bin" / name
    if not path.is_file():
        raise SystemExit(
            f"{name} is not installed. rust-toolchain.toml pins the llvm-tools "
            "component, which provides it next to rustc."
        )
    return path


def test_binary(deps: Path) -> Path:
    candidates = [
        path for path in deps.glob("seikika_secrets-*")
        if path.is_file() and path.suffix == "" and os.access(path, os.X_OK)
    ]
    if not candidates:
        raise SystemExit(f"no seikika-secrets test binary in {deps}")
    return max(candidates, key=lambda path: path.stat().st_mtime)


def main() -> int:
    os.chdir(ROOT)
    llvm_cov = llvm_tool("llvm-cov")
    llvm_profdata = llvm_tool("llvm-profdata")
    target = ROOT / "target" / "coverage"
    with tempfile.TemporaryDirectory(prefix="seikika-rust-cov-") as tmp:
        profile = Path(tmp) / "seikika-%p-%m.profraw"
        env = os.environ.copy()
        flags = env.get("RUSTFLAGS", "")
        if "-C instrument-coverage" not in flags:
            env["RUSTFLAGS"] = (flags + " -C instrument-coverage").strip()
        env["LLVM_PROFILE_FILE"] = str(profile)
        env["CARGO_TARGET_DIR"] = str(target)
        run = subprocess.run(
            [
                "cargo", "test", "--locked", "-p", "seikika-secrets", "--lib",
                "--no-default-features", "--color", "never",
            ],
            env=env,
            capture_output=True,
            text=True,
        )
        if run.returncode != 0:
            sys.stderr.write(run.stdout)
            sys.stderr.write(run.stderr)
            return run.returncode
        profraw = list(Path(tmp).glob("*.profraw"))
        if not profraw:
            print("llvm-cov produced no profile data", file=sys.stderr)
            return 1
        profdata = Path(tmp) / "coverage.profdata"
        merged = subprocess.run(
            [
                str(llvm_profdata), "merge", "-sparse",
                *[str(path) for path in profraw], "-o", str(profdata),
            ],
            capture_output=True,
            text=True,
        )
        if merged.returncode != 0:
            sys.stderr.write(merged.stderr)
            return merged.returncode or 1
        exported = subprocess.run(
            [
                str(llvm_cov), "export", "-format=lcov",
                f"-instr-profile={profdata}",
                str(test_binary(target / "debug" / "deps")),
            ],
            capture_output=True,
            text=True,
        )
        if exported.returncode != 0:
            sys.stderr.write(exported.stderr)
            return exported.returncode or 1
        records = coverage_records(
            exported.stdout,
            tool="llvm-cov",
            root=str(ROOT),
            keep=rust_source,
            package={"name": "seikika-secrets", "path": "crates/seikika-secrets"},
        )
    if not records:
        print("llvm-cov reported no seikika-secrets sources", file=sys.stderr)
        return 1
    for record in records:
        print(json.dumps({
            "type": "record",
            "kind": "crate-coverage",
            "externalId": f"crate:{record['name']}",
            "data": record,
        }))
    return 0


if __name__ == "__main__":
    sys.exit(main())
