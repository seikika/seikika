"""Exercise query, rollback and per-reader grants with disposable SQL data.

The two readers share the same CLI and administrator here. The controller
owns each plan, its pin and the monotonic source revision outside the DB.
No server import, issuer authentication or deletion is implied.
"""

import argparse
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import uuid
from contextlib import closing, contextmanager
from hashlib import sha256
from pathlib import Path

CLI = Path(os.getenv("SEIKIKA_BIN", "target/debug/seikika")).resolve()
PG = Path(os.getenv("PGBIN", "/usr/lib/postgresql/16/bin"))
QUERY = "SELECT epoch, name, hits FROM source_version CROSS JOIN results ORDER BY name"
CREATE = """
CREATE TABLE source_version(epoch INTEGER NOT NULL);
CREATE TABLE results(name TEXT PRIMARY KEY, hits INTEGER NOT NULL);
INSERT INTO source_version VALUES (1);
INSERT INTO results VALUES ('api', 8), ('web', 4);
"""
CHANGE = "BEGIN; UPDATE source_version SET epoch=2; UPDATE results SET hits=9;"
PORTAL = """
apiVersion: seikika.com/v1alpha1
portal: {name: inventory, owner: group:owners, seikika: "0.1"}
connectors:
  - {name: metrics, package: builtin:runner, runtime: in-image, records: [sample]}
kinds:
  - name: Service
    identityFrom: [connector:metrics]
    fields: {hits: {type: integer}}
    sources: {default: [connector:metrics]}
    map:
      - {from: metrics/sample, id: "'service:' + record.name", set: "{'hits': record.hits}"}
scorecards:
  - name: quality
    kind: Service
    owner: group:owners
    levels: [gold]
    rules:
      - {name: covered, level: gold, check: "entity.hits >= MINIMUM", fix: "Add tests."}
"""
SUBJECTS = ["service:api", "service:web"]


class SQLite:
    def __init__(self, root):
        self.db = root / "source.sqlite"
        self.copy = root / "backup.sqlite"

    def write(self, sql):
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript(sql)

    def rows(self):
        with closing(sqlite3.connect(self.db)) as db:
            return db.execute(QUERY).fetchall()

    def interrupt(self):
        # Exit without running the writer's cleanup or committing either update.
        subprocess.run(
            [
                sys.executable,
                "-I",
                "-c",
                "import os,sqlite3,sys; db=sqlite3.connect(sys.argv[1]); "
                "db.executescript(sys.argv[2]); os._exit(0)",
                self.db,
                CHANGE,
            ],
            check=True,
        )

    def backup(self, restore=False):
        with (
            closing(sqlite3.connect(self.db)) as db,
            closing(sqlite3.connect(self.copy)) as copy,
        ):
            if restore:
                copy.backup(db)
            else:
                db.backup(copy)


# PostgreSQL refuses to run as root, which a container or a cloud session often is.
AS_POSTGRES = {"user": "postgres"} if os.geteuid() == 0 else {}


class Postgres:
    def __init__(self, root):
        self.copy = root / "backup.dump"
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("PG")}
        self.env.update(PGHOST=str(root), PGDATABASE="postgres", PGUSER="postgres")

    def write(self, sql):
        return subprocess.run(
            [PG / "psql", "-XqAt", "-v", "ON_ERROR_STOP=1"],
            input=sql + "\n",
            env=self.env,
            text=True,
            stdout=subprocess.PIPE,
            check=True,
        ).stdout

    def rows(self):
        lines = self.write(QUERY + ";").splitlines()
        return [
            (int(epoch), name, int(hits))
            for epoch, name, hits in (line.split("|") for line in lines)
        ]

    def interrupt(self):
        # Closing the client connection before COMMIT discards its transaction.
        self.write(CHANGE + "\n\\q")

    def backup(self, restore=False):
        if restore:
            cmd = [
                PG / "pg_restore",
                "--single-transaction",
                "--clean",
                "-d",
                "postgres",
                self.copy,
            ]
        else:
            cmd = [PG / "pg_dump", "-Fc", "-f", self.copy]
        subprocess.run(cmd, env=self.env, check=True)


@contextmanager
def database(root, postgres):
    if not postgres:
        yield SQLite(root)
        return
    db = Postgres(root)
    if AS_POSTGRES:
        shutil.chown(root, "postgres")
    data = root / "pg"
    version = subprocess.check_output(
        [PG / "initdb", "--version"], env=db.env, text=True
    )
    if "(PostgreSQL) 16." not in version:
        raise RuntimeError(f"expected PostgreSQL 16, found {version.strip()}")
    subprocess.run(
        [PG / "initdb", "-U", "postgres", "-A", "trust", "-D", data],
        env=db.env,
        check=True,
        stdout=subprocess.DEVNULL,
        **AS_POSTGRES,
    )
    # A private socket in the owner's temporary directory. No TCP listener.
    with (data / "postgresql.conf").open("a") as conf:
        conf.write(f"\nlisten_addresses = ''\nunix_socket_directories = '{root}'\n")
    ctl = [PG / "pg_ctl", "-D", data, "-w"]
    try:
        subprocess.run([*ctl, "start", "-l", root / "pg.log"], env=db.env, check=True, **AS_POSTGRES)
    except subprocess.CalledProcessError:
        if (root / "pg.log").is_file():
            print((root / "pg.log").read_text()[-1500:], file=sys.stderr)
        raise
    try:
        yield db
    finally:
        subprocess.run([*ctl, "-m", "fast", "stop"], env=db.env, check=True, **AS_POSTGRES)


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def state(epoch):
    return {"scheme": "sql", "value": f"inventory:results:{epoch}"}


def source(issuer):
    return dict(
        connector="metrics",
        issuer=issuer,
        task=sha256(QUERY.encode()).hexdigest(),
        procedure="sql.hits.v1",
    )


def produce(db, issuer):
    # The revision and the rows belong to one statement snapshot.
    rows = db.rows()
    now = int(time.time())
    return dict(
        format="seikika.observations/1",
        scope="operations",
        portal="inventory",
        **source(issuer),
        state=state(rows[0][0]),
        artifact=sha256(encode(rows)).hexdigest(),
        observed=now,
        id=uuid.uuid4().hex,
        attempt=uuid.uuid4().hex,
        requires=[],
        extensions={},
        records=[
            dict(
                kind="sample",
                externalId="service:" + name,
                observed=now - 60,  # Simulate a delayed export.
                data=dict(name=name, hits=hits),
            )
            for _, name, hits in rows
        ],
    )


class Reader:
    def __init__(self, root, threshold):
        self.root = root
        root.mkdir()
        (root / "seikika.yaml").write_text(PORTAL.replace("MINIMUM", str(threshold)))
        self.plan = root / "plan.json"
        self.pin = None
        self.epoch = 0

    def grant(self, packet, issuer, epoch):
        # Local authorization runs outside the producer database. Check the
        # mapping used by this portal before issuing any new digest.
        rows = packet["records"]
        if (
            epoch <= self.epoch
            or packet["issuer"] != issuer
            or packet["state"] != state(epoch)
        ):
            return False
        if [row["externalId"] for row in rows] != SUBJECTS or any(
            row["externalId"] != "service:" + row["data"]["name"] for row in rows
        ):
            return False
        self.authorize(sha256(encode(packet)).hexdigest(), issuer, epoch)
        return True

    def authorize(self, digest, issuer, epoch):
        # The controller supplies the expected inventory independently of the query.
        policy = dict(
            format="seikika.plan/1",
            scope="operations",
            portal="inventory",
            state=state(epoch),
            sources=[
                dict(
                    **source(issuer),
                    sha256=digest,
                    maxAgeSeconds=300,
                    timestamped=True,
                    expected={"sample": SUBJECTS},
                    fields={"name": "string", "hits": "integer"},
                )
            ],
        )
        raw = encode(policy)
        self.plan.write_bytes(raw)
        self.pin = sha256(raw).hexdigest()
        self.epoch = epoch

    def evaluate(self, packet, expected=None):
        raw = encode(packet)
        (self.root / (sha256(raw).hexdigest() + ".json")).write_bytes(raw)
        if self.pin is None:
            assert expected is None
            return
        cmd = [
            CLI,
            "report",
            ".",
            "-o",
            "json",
            "--skip",
            "seikika,seikika-assessments",
            "--observations",
            self.plan,
            "--observations-sha256",
            self.pin,
            "--observation-state",
            "sql:" + state(self.epoch)["value"],
            "--collection",
            "require-existing",
        ]
        result = subprocess.run(
            cmd,
            cwd=self.root,
            env={**os.environ, "SEIKIKA_CONNECTORS_DIR": str(self.root)},
            capture_output=True,
            timeout=20,
        )
        if expected is None:
            assert result.returncode == 2 and not result.stdout, result
            return
        assert result.returncode == 0, result.stderr
        scores = json.loads(result.stdout)["scores"]["quality"]
        assert {k: v["rules"]["covered"] for k, v in scores.items()} == dict(
            zip(SUBJECTS, expected, strict=True)
        )


PARENT = """
apiVersion: seikika.com/v1alpha1
portal: {name: PARENT, owner: group:owners, seikika: "0.1"}
kinds:
  - name: Service
    identityFrom: [native]
    fields: {name: {type: string}}
    sources: {default: [native]}
federation:
  reportSources:
    child: {title: Child, audience: public, path: child.json}
"""


def compose(reader, root, observed):
    # Keep the transfer to older parents within the published report contract.
    older = Path(os.getenv("SEIKIKA_PREVIOUS_BIN", CLI)).resolve()
    payload = None
    for level, program in [("inventory", CLI), ("division", older), ("company", CLI)]:
        work = reader.root if payload is None else root / level
        cmd = [
            program,
            "report",
            ".",
            "-o",
            "web",
            "--out",
            "out",
            "--skip",
            "seikika,seikika-assessments",
        ]
        if payload is None:
            cmd.extend(
                [
                    "--observations",
                    reader.plan,
                    "--observations-sha256",
                    reader.pin,
                    "--observation-state",
                    "sql:" + state(reader.epoch)["value"],
                ]
            )
        else:
            work.mkdir()
            (work / "seikika.yaml").write_text(PARENT.replace("PARENT", level))
            (work / "child.json").write_bytes(payload)
        subprocess.run(
            cmd,
            cwd=work,
            env={**os.environ, "SEIKIKA_CONNECTORS_DIR": str(work)},
            timeout=25,
            check=True,
        )
        payload = (work / "out/report.json").read_bytes()
        report = json.loads(payload)
        assert report["portalName"] == level
    for expected in ["division", "inventory"]:
        (child,) = report["children"]
        assert child["key"] == "child"
        report = child["report"]
        assert report["portalName"] == expected
    stamp = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(observed))
    assert report["publication"]["asOf"] == stamp, report["publication"]
    assert set(report["scores"]["quality"]) == set(SUBJECTS)
    for name in SUBJECTS:
        assert report["scores"]["quality"][name]["rules"]["covered"] == "pass"
        assert report["entities"][name]["fields"]["hits"] == 9
    version = subprocess.check_output([older, "--version"], text=True).strip()
    print("Three-level publication replay passed through", version)


def exercise(db, root):
    db.write(CREATE)
    first = produce(db, "publisher")
    db.backup()
    db.interrupt()
    assert sha256(encode(db.rows())).hexdigest() == first["artifact"]
    east, west = Reader(root / "east", 5), Reader(root / "west", 4)
    for reader in east, west:
        assert reader.grant(first, "publisher", 1)
    east.evaluate(first, ["pass", "fail"])
    west.evaluate(first, ["pass", "pass"])
    grant = east.plan.read_bytes()
    east.plan.unlink()
    east.evaluate(first)
    east.pin = None
    east.plan.write_bytes(grant)
    east.evaluate(first)
    assert not east.grant(first, "publisher", 1)
    west.evaluate(first, ["pass", "pass"])
    db.write(CHANGE + " COMMIT;")
    second = produce(db, "replacement")
    altered = dict(
        second,
        records=[
            dict(second["records"][0], data=dict(name="other", hits=9)),
            second["records"][1],
        ],
    )
    assert not east.grant(altered, "replacement", 2)
    assert east.grant(second, "replacement", 2)
    east.evaluate(second, ["pass", "pass"])
    current = east.plan.read_bytes()
    east.plan.write_bytes(current + b" ")
    east.evaluate(second)
    east.plan.write_bytes(grant)
    east.evaluate(first)
    east.plan.write_bytes(current)
    db.backup(restore=True)
    restored = produce(db, "replacement")
    assert restored["artifact"] == first["artifact"]
    for bad in [
        restored,
        dict(second, scope="other"),
        dict(second, issuer="publisher"),
        dict(second, records=second["records"][:1]),
        dict(second, format="seikika.observations/0"),
        dict(
            second,
            records=[
                dict(second["records"][0], externalId="service:other"),
                second["records"][1],
            ],
        ),
    ]:
        # Give even the negative controls valid pins to isolate semantic checks.
        east.authorize(sha256(encode(bad)).hexdigest(), "replacement", 2)
        east.evaluate(bad)
    # External sequence survives restore. Even a writer that reuses epoch
    # two cannot replace its original observations.
    db.write("UPDATE source_version SET epoch=2;")
    assert not east.grant(produce(db, "replacement"), "replacement", 2)
    db.write(
        "BEGIN; UPDATE source_version SET epoch=3; UPDATE results SET hits=9; COMMIT;"
    )
    recovered = produce(db, "replacement")
    assert east.grant(recovered, "replacement", 3)
    east.evaluate(recovered, ["pass", "pass"])
    west.evaluate(first, ["pass", "pass"])

    compose(east, root, min(r["observed"] for r in recovered["records"]))


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--postgres",
        action="store_true",
        help="require a disposable PostgreSQL cluster",
    )
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="observations-", dir="/tmp") as directory:
        root = Path(directory)
        with database(root, args.postgres) as db:
            exercise(db, root)
            print(
                type(db).__name__,
                "passed snapshot, rollback, restore, two policies, rotation and replay",
            )
