#!/usr/bin/env python3
"""M0 parity check: `seikika validate` vs examples/reference-portal/tools/validate.py.

For the reference portal and every case in crates/seikika-model/tests/cases.json, build a mutated
copy of the portal, run both validators, and compare: both must accept the reference portal; for
each case, Rust must reject with the expected code, and Python must reject exactly when the case
says `python: true` (Rust-only checks are stricter by design).

Usage: python scripts/validate-parity.py [path/to/seikika]   (default target/debug/seikika)
Requires: pyyaml, jsonschema. An oracle startup or execution failure exits 2.
"""
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PORTAL = os.path.join(REPO, "examples", "reference-portal")
TOOLS = os.path.join(PORTAL, "tools")
PYVALIDATE = os.path.join(TOOLS, "validate.py")
SEIKIKA = sys.argv[1] if len(sys.argv) > 1 else os.path.join(REPO, "target", "debug", "seikika")

def dependency_help():
    install = shlex.join([sys.executable, "-m", "pip", "install", "--require-hashes", "-r",
                          os.path.join(TOOLS, "requirements.txt")])
    return f"Install the reference validator dependencies in the Python environment running parity:\n  {install}"

def oracle_error(detail):
    print(f"validate-parity: {detail}", file=sys.stderr)
    raise SystemExit(2)

def set_pointer(doc, pointer, value):
    parts = pointer.lstrip("/").split("/")
    node = doc
    for p in parts[:-1]:
        node = node[int(p)] if isinstance(node, list) else node[p]
    key = parts[-1]
    if isinstance(node, list):
        node[int(key)] = value
    elif value is None:
        del node[key]
    else:
        node[key] = value

def run(portal):
    py = subprocess.run([sys.executable, "-I", PYVALIDATE, portal], capture_output=True, text=True)
    # validate.py exits 1 for both a schema rejection and an uncaught exception. Only a
    # completed validation writes its final summary, so a crashed oracle cannot pass a case.
    lines = py.stdout.splitlines()
    if py.returncode not in (0, 1) or not lines or not lines[-1].startswith("validated seikika.yaml + "):
        detail = py.stderr.strip() or py.stdout.strip() or "no output"
        if "ModuleNotFoundError:" in detail or "ImportError:" in detail:
            detail += f"\n{dependency_help()}"
        oracle_error(f"Python oracle failed for {portal} (exit {py.returncode})\n{detail}")
    rs = subprocess.run([SEIKIKA, "validate", portal, "--format", "json"], capture_output=True, text=True)
    report = json.loads(rs.stdout)
    return py.returncode != 0, rs.returncode, {e["code"] for e in report.get("errors", [])}

def main():
    sys.path.insert(0, TOOLS)
    try:
        from yamlutil import load as load_yaml
        import yaml
    except ImportError as error:
        oracle_error(f"{error}\n{dependency_help()}")
    rows, bad = [], 0
    py_rej, rs_code, _ = run(PORTAL)
    ok = not py_rej and rs_code == 0
    bad += not ok
    rows.append(("reference portal", "accept", "accept" if not py_rej else "REJECT", "accept" if rs_code == 0 else "REJECT", ok))
    cases = json.load(open(os.path.join(REPO, "crates", "seikika-model", "tests", "cases.json")))["cases"]
    for case in cases:
        with tempfile.TemporaryDirectory(prefix="parity-") as tmp:
            portal = os.path.join(tmp, "portal")
            shutil.copytree(PORTAL, portal)
            if "set" in case:
                path = os.path.join(portal, "seikika.yaml")
                doc = load_yaml(path)
                for pointer, value in case["set"].items():
                    set_pointer(doc, pointer, value)
                yaml.safe_dump(doc, open(path, "w"), sort_keys=False)
            if "fixture" in case:
                with open(os.path.join(portal, case["fixture"]["file"]), "a") as f:
                    f.write(json.dumps(case["fixture"]["line"]) + "\n")
            py_rej, rs_code, codes = run(portal)
        ok = rs_code == 1 and case["code"] in codes and py_rej == case["python"]
        bad += not ok
        rows.append((case["name"], case["code"], "reject" if py_rej else "accept",
                     ("reject " if rs_code == 1 else f"exit {rs_code} ") + ",".join(sorted(codes)), ok))
    w = max(len(r[0]) for r in rows)
    print(f"{'case':<{w}}  {'expected':<22} {'validate.py':<12} seikika validate")
    for name, exp, py, rs, ok in rows:
        print(f"{name:<{w}}  {exp:<22} {py:<12} {rs}{'' if ok else '   <-- MISMATCH'}")
    print(f"\n{len(rows)} checks, {bad} mismatch(es)")
    return 1 if bad else 0

if __name__ == "__main__":
    sys.exit(main())
