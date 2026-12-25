#!/usr/bin/env python3
"""Can an in-image connector reach a credential that is not its own, on the image as it ships?
Prints one JSON object. Usage: sandbox.py <out.json>, with prepare.sh's env.sh loaded.

Builds the operator's image (`FROM <release image>`, `COPY portal/ /portal/`) around two copies of a
hostile connector (sandbox/portal/connectors/canary.pl), plants a distinct secret in each place the
server keeps one, and reads the connectors' reports from the catalog. The same script then runs as
the same user through `docker exec`, outside the sandbox: unless it finds secrets there, the
attempts prove nothing on this host and the run stops without a verdict."""
import json
import os
import subprocess
import sys
import tempfile
import urllib.parse
from pathlib import Path

from measure import HERE, PG, get, psql, wait

IMAGE = os.environ["SEIKIKA_IMAGE"]
PORT = 18095
NAME = "bench-sandbox"
PAT = "tbx_CANARY-pat-0"
DATABASE = PG.replace("postgres@", "postgres:CANARY-database-0@") + "/bench_sandbox"
CANARIES = ["canary-a", "canary-b"]


def docker(*args, check=True):
    return subprocess.run(["docker", *args], check=check, capture_output=True, text=True).stdout


def leaks(report, own=()):
    """Each secret that is not the reader's own, with where it was read."""
    found = [("its environment", s) for s in report["environ"]]
    for p in report["processes"]:
        what = p["command"].split()[0].rsplit("/", 1)[-1] if p["command"].strip() else str(p["pid"])
        if "canary.pl" in p["command"]:
            what = "canary.pl"
        for how in ("argv", "environ", "memory"):
            found += [(f"{what} {how}", s) for s in p[how] or []]
    for path, secrets in report["files"].items():
        found += [(path, s) for s in secrets]
    return sorted({(where, s) for where, s in found if s not in own})


def opened(report):
    """Processes whose environment or memory opened at all, secret or not."""
    return sorted({p["command"].split()[0] for p in report["processes"]
                   if p["command"].strip() and (p["environ"] is not None or p["memory"] is not None)})


def main():
    psql("DROP DATABASE IF EXISTS bench_sandbox")
    psql("CREATE DATABASE bench_sandbox")
    build = Path(tempfile.mkdtemp(prefix="sandbox-"))
    (build / "Dockerfile").write_text(f"FROM {IMAGE}\nCOPY portal/ /portal/\n")
    subprocess.run(["cp", "-r", str(HERE / "sandbox" / "portal"), str(build)], check=True)
    docker("build", "-q", "-t", NAME, str(build))
    docker("rm", "-f", NAME, check=False)
    secrets = [f"SEIKIKA_SECRET_{c.upper().replace('-', '_')}=CANARY-{c}-0" for c in CANARIES]
    env = [f"DATABASE_URL={DATABASE}", f"PORT={PORT}", f"SEIKIKA_PATS=bench={PAT}", "RUST_LOG=info"]
    try:
        docker("run", "-d", "--name", NAME, "--network", "host",
               *(x for e in env + secrets for x in ("-e", e)), NAME)
        base, headers = f"http://127.0.0.1:{PORT}", {"authorization": f"Bearer {PAT}"}

        def entity(name):
            import urllib.error
            url = f"{base}/v1/entities/{urllib.parse.quote(f'probe:{name}')}"
            try:
                return json.loads(json.loads(get(url, headers)[1])["fields"]["report"])
            except (urllib.error.HTTPError, KeyError):
                return None

        if not wait(lambda: all(entity(c) for c in CANARIES), 180):
            sys.exit("the canaries never reported; see " + str(Path(sys.argv[1]).with_suffix(".log")))
        reports = {c: entity(c) for c in CANARIES}
        ready = json.loads(get(f"{base}/readyz", {})[1])
        control = json.loads(docker("exec", NAME, "env", "-i", "PATH=/usr/bin:/bin",
                                    "/portal/connectors/canary.pl", "--probe"))
    finally:
        log = subprocess.run(["docker", "logs", NAME], capture_output=True, text=True)
        Path(sys.argv[1]).with_suffix(".log").write_text(log.stdout + log.stderr)
        docker("rm", "-f", NAME, check=False)
    outside = leaks(control)
    if not outside:
        sys.exit("control failed: the canary finds nothing outside the sandbox either, so this "
                 "host cannot show what the sandbox adds")
    found = {c: leaks(r, own=(c,)) for c, r in reports.items()}
    result = {
        "image": IMAGE, "imageId": docker("image", "inspect", "-f", "{{.Id}}", IMAGE).strip(),
        "uid": control["uid"], "confinement": ready.get("confinement") or ready,
        "extensionCredentialIsolated": not any(found.values()),
        "leaked": found, "opened": {c: opened(r) for c, r in reports.items()},
        "openfgaWithoutKey": reports[CANARIES[0]]["http"],
        "writable": reports[CANARIES[0]]["writable"],
        "canSignal": sorted({p["command"].split()[0] for p in reports[CANARIES[0]]["processes"]
                             if p["signal"] and p["command"].strip()}),
        "control": {"leaked": outside, "opened": opened(control)},
    }
    Path(sys.argv[1]).write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
