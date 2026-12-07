#!/usr/bin/env python3
"""The DX federation example, run for real against a stand-in for DX Data Cloud.

DX custom tables are Postgres tables in the `custom` schema of a DX Data Cloud database
(https://docs.getdx.com/custom-tables/). This script stands up Postgres 16 the way DX hands it to
a customer: password (SCRAM) login, a `custom` schema, a DB user with read_write scope that may
create tables there and one with read scope that may only read, and DX-managed tables with the
documented columns. Then it runs the example: both team portals score their fixtures and publish
through seikika_dx.py, the organization's portal reads them back, the README's SQL runs as DX
would run it, and the failure paths (tampering, staleness, a wrong password, a read-only
publisher, the organization workflow's gate) behave as the README says. Each case prints PASS or
FAIL; any FAIL exits 1.

Needs: target/debug/seikika (SEIKIKA_BIN names another build), Postgres 16 binaries (PGBIN,
default /usr/lib/postgresql/16/bin), psql, bash and jq.
"""

import hashlib
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
BIN = Path(os.environ.get("SEIKIKA_BIN", ROOT / "target" / "debug" / "seikika"))
PGBIN = Path(os.environ.get("PGBIN", "/usr/lib/postgresql/16/bin"))
FITTING = HERE / "seikika_dx.py"
RUNAS = ["runuser", "-u", "postgres", "--"] if os.geteuid() == 0 else []
PASSWORDS = {"dx_admin": "admin-pw", "dx_rw": "rw-pw", "dx_ro": "ro-pw"}

RESULTS = []


def case(name):
    def wrap(fn):
        started = time.monotonic()
        try:
            detail = fn() or ""
            RESULTS.append(("PASS", name, detail))
        except AssertionError as e:
            RESULTS.append(("FAIL", name, str(e)))
        except Exception as e:  # a crashed case is a failed case
            RESULTS.append(("FAIL", name, f"{type(e).__name__}: {e}"))
        status, _, detail = RESULTS[-1]
        print(f"{status}  {name}: {detail} ({time.monotonic() - started:.1f}s)", flush=True)
        return fn

    return wrap


class DX:
    """Postgres 16 shaped like a DX Data Cloud database."""

    def __init__(self, work):
        self.dir = work / "pg"
        self.port = next(p for p in range(55460, 55520) if self.free(p))

    @staticmethod
    def free(port):
        with socket.socket() as s:
            return s.connect_ex(("127.0.0.1", port)) != 0

    def start(self):
        self.dir.mkdir()
        pwfile = self.dir / "pw"
        pwfile.write_text(PASSWORDS["dx_admin"] + "\n")
        if RUNAS:
            shutil.chown(self.dir, "postgres")
            shutil.chown(pwfile, "postgres")
        subprocess.run([*RUNAS, PGBIN / "initdb", "-A", "scram-sha-256", "-U", "dx_admin",
                        "--pwfile", pwfile, "-D", self.dir / "data"],
                       check=True, stdout=subprocess.DEVNULL)
        subprocess.run([*RUNAS, PGBIN / "pg_ctl", "-D", self.dir / "data", "-w", "-o",
                        f"-p {self.port} -k {self.dir} -c listen_addresses=127.0.0.1",
                        "-l", self.dir / "log", "start"], check=True, stdout=subprocess.DEVNULL)
        self.sql("CREATE DATABASE dxdc", db="postgres")
        # DX's side: the custom schema, two DB users and DX-managed tables (documented columns
        # only), which both scopes can read but neither may change.
        self.sql("""
            CREATE SCHEMA custom;
            CREATE ROLE dx_rw LOGIN PASSWORD 'rw-pw';
            CREATE ROLE dx_ro LOGIN PASSWORD 'ro-pw';
            REVOKE CREATE ON SCHEMA public FROM PUBLIC;
            GRANT USAGE, CREATE ON SCHEMA custom TO dx_rw;
            GRANT USAGE ON SCHEMA custom TO dx_ro;
            ALTER DEFAULT PRIVILEGES FOR ROLE dx_rw IN SCHEMA custom GRANT SELECT ON TABLES TO dx_ro;
            CREATE TABLE repos (id BIGINT PRIMARY KEY, source TEXT, organization TEXT, name TEXT,
                                source_table_id BIGINT, external_url TEXT);
            CREATE TABLE github_pulls (id BIGINT PRIMARY KEY, repository_id BIGINT,
                                       created TIMESTAMP, merged TIMESTAMP, open_to_merge INTEGER);
            GRANT SELECT ON repos, github_pulls TO dx_rw, dx_ro;
        """)

    def stop(self):
        subprocess.run([*RUNAS, PGBIN / "pg_ctl", "-D", self.dir / "data", "-w", "-m", "fast",
                        "stop"], check=False, stdout=subprocess.DEVNULL)

    def url(self, user, password=None, port=None):
        password = PASSWORDS[user] if password is None else password
        return f"postgres://{user}:{password}@127.0.0.1:{port or self.port}/dxdc?sslmode=disable"

    def sql(self, script, user="dx_admin", db="dxdc"):
        env = {**os.environ, "PGPASSWORD": PASSWORDS[user]}
        done = subprocess.run(
            ["psql", "--no-psqlrc", "-h", "127.0.0.1", "-p", str(self.port), "-U", user, "-d", db,
             "-v", "ON_ERROR_STOP=1", "-Atq", "-F", "\t", "-c", script],
            env=env, capture_output=True, text=True, check=False)
        assert done.returncode == 0, f"psql as {user}: {done.stderr.strip()}"
        return [line.split("\t") for line in done.stdout.splitlines() if line]


def fitting(url, *args, extra_env=None):
    env = {k: v for k, v in os.environ.items() if not k.startswith(("PG", "GITHUB_"))}
    env.update({"DX_DATACLOUD_URL": url, **(extra_env or {})})
    return subprocess.run([sys.executable, FITTING, *map(str, args)], env=env, capture_output=True,
                          check=False)


def seikika(*args, env=None):
    base = {k: v for k, v in os.environ.items() if not k.startswith("PG")}
    base.update(env or {})
    return subprocess.run([BIN, *map(str, args)], env=base, capture_output=True, text=True,
                          check=False)


def readme_sql():
    """The SQL blocks of the README, each after a `<!-- dx-sql: NAME -->` marker."""
    text = (HERE / "README.md").read_text()
    blocks = dict(re.findall(r"<!-- dx-sql: ([a-z-]+) -->\s*```sql\n(.*?)```", text, re.S))
    assert blocks, "README.md has no dx-sql blocks"
    return blocks


def scorecard_check(dx, sql, identifier):
    """Run a DX scorecard check as DX does: $entity_identifier becomes the entity's identifier."""
    rows = dx.sql(sql.replace("$entity_identifier", f"'{identifier}'"), user="dx_ro")
    assert len(rows) == 1, f"{identifier}: a check must return one row, got {rows}"
    return tuple(rows[0])


def org_gate(report):
    """The organization workflow's "Every team was read" step, as GitHub runs a `run:` block."""
    lines = (HERE / "workflows" / "org.yml").read_text().splitlines()
    start = next(i for i, line in enumerate(lines) if "name: Every team was read" in line)
    run = next(i for i in range(start, len(lines)) if lines[i].strip() == "run: |")
    indent = len(lines[run]) - len(lines[run].lstrip())
    body = []
    for line in lines[run + 1:]:
        if line.strip() and len(line) - len(line.lstrip()) <= indent:
            break
        body.append(line)
    done = subprocess.run(["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c",
                           "\n".join(body)], env={**os.environ, "REPORT": str(report)},
                          capture_output=True, text=True, check=False)
    return done.returncode, done.stdout


def main():
    for tool in ("psql", "jq", "bash"):
        assert shutil.which(tool), f"{tool} is not installed"
    assert BIN.exists(), f"{BIN} is missing: cargo build -p seikika-cli"
    work = Path(tempfile.mkdtemp(prefix="seikika-dx-"))
    if RUNAS:
        os.chmod(work, 0o755)
    dx = DX(work)
    try:
        dx.start()
        run(dx, work)
    finally:
        dx.stop()
        if os.environ.get("KEEP"):
            print(f"kept {work}")
        else:
            shutil.rmtree(work, ignore_errors=True)
    failed = [r for r in RESULTS if r[0] == "FAIL"]
    print(f"\n{len(RESULTS) - len(failed)} passed, {len(failed)} failed")
    return 1 if failed else 0


def run(dx, work):
    rw, ro = dx.url("dx_rw"), dx.url("dx_ro")
    team = {}

    @case("each team portal scores its fixtures into report.json")
    def _():
        for name in ("payments", "platform"):
            done = seikika("report", HERE / name, "--fixtures", "-o", "web", "--out", work / name)
            assert done.returncode == 0, f"{name}: {done.stderr[-500:]}"
            team[name] = (work / name / "report.json").read_bytes()
        levels = {n: {e: s["level"] for e, s in json.loads(b)["scores"]["repo-hygiene"].items()}
                  for n, b in team.items()}
        assert levels == {
            "payments": {"repository:acme/ledger": "bronze", "repository:acme/payments-api": "silver"},
            "platform": {"repository:acme/build-images": "none",
                         "repository:acme/platform-infra": "silver"},
        }, levels
        return "payments: silver + bronze; platform: silver + none"

    @case("the read_write user publishes; the custom tables are created on first use")
    def _():
        for name, generation in (("payments", 10), ("platform", 11)):
            done = fitting(rw, "publish", work / name / "report.json", "--portal", name,
                           "--generation", generation)
            assert done.returncode == 0, done.stderr.decode()
        counts = dx.sql("SELECT portal, (SELECT count(*) FROM custom.seikika_levels l"
                        " WHERE l.portal = p.portal), (SELECT count(*) FROM"
                        " custom.seikika_rule_outcomes o WHERE o.portal = p.portal)"
                        " FROM custom.seikika_publications p ORDER BY portal")
        assert counts == [["payments", "2", "8"], ["platform", "2", "8"]], counts
        return "2 levels and 8 rule outcomes per portal"

    @case("read prints the newest publication byte for byte")
    def _():
        for name in ("payments", "platform"):
            done = fitting(ro, "read", "--portal", name, "--max-age", "7d")
            assert done.returncode == 0, done.stderr.decode()
            assert done.stdout == team[name], f"{name}: the bytes differ"
        return "read scope, both portals identical"

    @case("publishing a generation again replaces it")
    def _():
        before = dx.sql("SELECT count(*) FROM custom.seikika_rule_outcomes")
        done = fitting(rw, "publish", work / "payments" / "report.json", "--portal", "payments",
                       "--generation", 10)
        assert done.returncode == 0, done.stderr.decode()
        after = dx.sql("SELECT count(*) FROM custom.seikika_rule_outcomes")
        assert before == after == [["16"]], (before, after)
        return "16 rule outcomes before and after"

    @case("an older generation published late does not replace the newest")
    def _():
        late = work / "late.json"
        late.write_bytes(team["payments"] + b"\n")
        done = fitting(rw, "publish", late, "--portal", "payments", "--generation", 5)
        assert done.returncode == 0, done.stderr.decode()
        done = fitting(ro, "read", "--portal", "payments")
        assert done.stdout == team["payments"], "read returned generation 5"
        return "generation 10 still read"

    @case("in GitHub Actions the run number, run URL and commit are recorded")
    def _():
        done = fitting(rw, "publish", work / "platform" / "report.json", "--portal", "platform",
                       extra_env={"GITHUB_RUN_NUMBER": "12", "GITHUB_RUN_ID": "987",
                                  "GITHUB_SERVER_URL": "https://github.com",
                                  "GITHUB_REPOSITORY": "acme/platform-infra",
                                  "GITHUB_SHA": "0123abcd"})
        assert done.returncode == 0, done.stderr.decode()
        row = dx.sql("SELECT generation, source, commit_sha, sha256 FROM"
                     " custom.seikika_publications WHERE portal = 'platform'"
                     " ORDER BY generation DESC LIMIT 1")
        expected = ["12", "https://github.com/acme/platform-infra/actions/runs/987", "0123abcd",
                    hashlib.sha256(team["platform"]).hexdigest()]
        assert row == [expected], row
        return "generation 12 from GITHUB_RUN_NUMBER"

    @case("the read-scope user cannot publish")
    def _():
        done = fitting(ro, "publish", work / "payments" / "report.json", "--portal", "payments",
                       "--generation", 99)
        err = done.stderr.decode()
        assert done.returncode == 2 and "permission denied" in err, (done.returncode, err)
        assert dx.sql("SELECT count(*) FROM custom.seikika_publications WHERE generation = 99") \
            == [["0"]]
        return next(line for line in err.splitlines() if "permission denied" in line)[-60:]

    @case("the organization's portal reads both teams from DX")
    def _():
        done = seikika("report", HERE / "org", "-o", "web", "--out", work / "org",
                       env={"DX_DATACLOUD_URL": ro})
        assert done.returncode == 0, done.stderr[-500:]
        org = json.loads((work / "org" / "report.json").read_text())
        children = {c["key"]: c for c in org["children"]}
        assert sorted(children) == ["payments", "platform"], sorted(children)
        for name, child in children.items():
            assert child["source"]["status"] == "fresh", (name, child["source"])
            assert child["source"]["transport"] == "command", child["source"]
            assert child["digest"] == hashlib.sha256(team[name]).hexdigest(), name
        code, out = org_gate(work / "org" / "report.json")
        assert code == 0 and "::warning" not in out, (code, out)
        return "2 children fresh, digests equal the teams' report.json; the gate passes"

    sql = readme_sql()

    @case("README: the level check gives PASS, WARN and FAIL as DX expects")
    def _():
        got = {i: scorecard_check(dx, sql["level-check"], i) for i in
               ("payments-api", "ledger", "platform-infra", "build-images", "billing")}
        assert got == {
            "payments-api": ("PASS", "silver"), "ledger": ("WARN", "bronze"),
            "platform-infra": ("PASS", "silver"), "build-images": ("FAIL", "none"),
            "billing": ("FAIL", "not scored by Seikika"),
        }, got
        return ", ".join(f"{i} {s}" for i, (s, _) in got.items())

    @case("README: the rule check reports the failing rule's evidence")
    def _():
        got = {i: scorecard_check(dx, sql["rule-check"], i) for i in
               ("payments-api", "ledger", "billing")}
        assert got == {
            "payments-api": ("PASS", "pass"),
            "ledger": ("FAIL", "no readable LICENSE at the root"),
            "billing": ("FAIL", "not scored by Seikika"),
        }, got
        return "ledger FAIL: no readable LICENSE at the root"

    @case("README: Data Studio joins the levels with DX's pull requests")
    def _():
        dx.sql("""
            INSERT INTO repos VALUES
              (1, 'github', 'acme', 'payments-api', 101, 'https://github.com/acme/payments-api'),
              (2, 'github', 'acme', 'ledger', 102, 'https://github.com/acme/ledger'),
              (3, 'github', 'acme', 'platform-infra', 103, 'https://github.com/acme/platform-infra'),
              (4, 'github', 'acme', 'build-images', 104, 'https://github.com/acme/build-images'),
              (5, 'gitlab', 'acme', 'ledger', 205, 'https://gitlab.example/acme/ledger');
            INSERT INTO github_pulls VALUES
              (1, 101, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 7200),
              (2, 101, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 14400),
              (3, 101, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 21600),
              (4, 103, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 28800),
              (5, 102, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 36000),
              (6, 104, NOW() - INTERVAL '5 days', NOW() - INTERVAL '1 day', 108000),
              (7, 104, NOW() - INTERVAL '5 days', NOW() - INTERVAL '1 day', 180000),
              (8, 104, NOW() - INTERVAL '99 days', NOW() - INTERVAL '90 days', 999999),
              (9, 205, NOW() - INTERVAL '3 days', NOW() - INTERVAL '2 days', 3600);
        """)
        got = dx.sql(sql["merge-time"], user="dx_ro")
        expected = [["silver", "2", "4", "5.0"], ["bronze", "1", "1", "10.0"],
                    ["none", "1", "2", "40.0"]]
        assert got == expected, got
        return "silver 5.0 h, bronze 10.0 h, none 40.0 h median to merge"

    @case("README: the daily trend counts each portal's last generation of the day")
    def _():
        got = dx.sql(sql["trend"], user="dx_ro")
        today = dx.sql("SELECT CURRENT_DATE")[0][0]
        assert got == [[today, "silver", "2"], [today, "bronze", "1"], [today, "none", "1"]], got
        return f"{today}: 2 silver, 1 bronze, 1 none"

    @case("a tampered publication is refused; the other team is still read")
    def _():
        dx.sql("UPDATE custom.seikika_publications SET report = report || ' '"
               " WHERE portal = 'payments' AND generation = 10")
        done = fitting(ro, "read", "--portal", "payments")
        assert done.returncode == 1 and b"SHA-256" in done.stderr, done.stderr
        out = work / "org-tampered"
        done = seikika("report", HERE / "org", "-o", "web", "--out", out,
                       env={"DX_DATACLOUD_URL": ro})
        assert done.returncode == 0, done.stderr[-500:]
        children = {c["key"]: c["source"] for c in
                    json.loads((out / "report.json").read_text())["children"]}
        assert children["payments"]["status"] == "unavailable", children["payments"]
        assert "SHA-256" in children["payments"].get("error", ""), children["payments"]
        assert children["platform"]["status"] == "fresh", children["platform"]
        code, warnings = org_gate(out / "report.json")
        assert code == 0 and "::warning title=payments not read::" in warnings, (code, warnings)
        return "payments unavailable with a warning, platform fresh, the portal still deploys"

    @case("a publication older than --max-age is refused")
    def _():
        dx.sql("UPDATE custom.seikika_publications SET published_at = NOW() - INTERVAL '8 days'"
               " WHERE portal = 'platform'")
        done = fitting(ro, "read", "--portal", "platform", "--max-age", "7d")
        assert done.returncode == 1 and b"older than 7d" in done.stderr, done.stderr
        assert fitting(ro, "read", "--portal", "platform").returncode == 0
        return done.stderr.decode().strip()

    @case("when no team can be read, the organization workflow stops before deploying")
    def _():
        out = work / "org-stale"
        done = seikika("report", HERE / "org", "-o", "web", "--out", out,
                       env={"DX_DATACLOUD_URL": ro})
        assert done.returncode == 0, done.stderr[-500:]
        code, stdout = org_gate(out / "report.json")
        assert code == 1 and "::error::" in stdout, (code, stdout)
        assert stdout.count("::warning") == 2, stdout
        return "two warnings, then exit 1"

    @case("a wrong password fails without naming the host, user or password")
    def _():
        bad = dx.url("dx_ro", password="not-the-password")
        done = fitting(bad, "read", "--portal", "payments")
        err = done.stderr.decode()
        assert done.returncode == 2, (done.returncode, err)
        assert "<user>" in err and "<host>" in err, err
        for secret in ("dx_ro", "127.0.0.1", "not-the-password"):
            assert secret not in err, f"{secret!r} in {err!r}"
        out = work / "org-denied"
        seikika("report", HERE / "org", "-o", "web", "--out", out, env={"DX_DATACLOUD_URL": bad})
        text = (out / "report.json").read_text()
        assert "dx_ro" not in text and "not-the-password" not in text, "the org report leaks"
        return err.strip()[:120]

    @case("an unreachable database, a missing portal and a non-report are errors")
    def _():
        closed = next(p for p in range(55520, 55600) if dx.free(p))
        done = fitting(dx.url("dx_ro", port=closed), "read", "--portal", "payments")
        assert done.returncode == 2, done.stderr
        done = fitting(ro, "read", "--portal", "billing")
        assert done.returncode == 1 and b"no publication" in done.stderr, done.stderr
        junk = work / "junk.json"
        junk.write_text('{"portal": "x"}')
        done = fitting(rw, "publish", junk, "--portal", "payments", "--generation", 1)
        assert done.returncode == 2 and b"not a Seikika report" in done.stderr, done.stderr
        done = fitting(rw, "publish", work / "payments" / "report.json", "--portal", "Pay ments",
                       "--generation", 1)
        assert done.returncode == 2, done.stderr
        return "exit 2, 1, 2, 2"

    @case("--keep prunes old generations from all three tables")
    def _():
        for generation in (20, 21, 22):
            done = fitting(rw, "publish", work / "platform" / "report.json", "--portal",
                           "platform", "--generation", generation, "--keep", 2)
            assert done.returncode == 0, done.stderr.decode()
        got = dx.sql("SELECT 'p', generation FROM custom.seikika_publications"
                     " WHERE portal = 'platform' UNION SELECT 'l', generation FROM"
                     " custom.seikika_levels WHERE portal = 'platform' UNION SELECT 'o', generation"
                     " FROM custom.seikika_rule_outcomes WHERE portal = 'platform' ORDER BY 1, 2")
        assert got == [[t, g] for t in "lop" for g in ("21", "22")], got
        payments = dx.sql("SELECT count(*) FROM custom.seikika_publications"
                          " WHERE portal = 'payments'")
        assert payments == [["2"]], payments
        return "platform keeps 21 and 22; payments untouched"


if __name__ == "__main__":
    sys.exit(main())
