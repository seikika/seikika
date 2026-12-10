"""External test workload. The native executor calls /job; probes independently read target state."""
from contextlib import closing, contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import shlex
import sqlite3
import subprocess
import threading
from urllib.request import urlopen


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], text=True, stderr=subprocess.PIPE).strip()


class Target:
    def __init__(self, work, example):
        self.work = work
        self.example = example
        self.release = "v41"
        self.deployed = self.healthy = "v42"
        self.receipts = []
        self.received = threading.Event()
        self.finish = threading.Event()
        self.plan_entered = threading.Event()
        self.plan_release = threading.Event()
        self.plan_release.set()
        self.fail = False
        self.origin = work.parent / "origin.git"
        self.db = work.parent / "development.sqlite"
        self.binding = work.parent / "checkout.binding"
        if example == "fix":
            git(work, "init", "-q", "-b", "main")
            git(work, "config", "user.name", "Replay Maintainer")
            git(work, "config", "user.email", "maintainer@example.test")
            git(work, "commit", "--allow-empty", "-qm", "initial")
            git(work, "init", "-q", "--bare", str(self.origin))
            git(work, "remote", "add", "origin", str(self.origin))
            git(work, "push", "-q", "origin", "main")

    def mutate(self, event, run):
        if event == "edit":
            self.release = "v40"
        elif event == "manual":
            (self.work / "SECURITY.md").write_text("Independent maintainer's policy\n")
            git(self.work, "add", "SECURITY.md")
            git(self.work, "commit", "-qm", "Independent fix")
            git(self.work, "push", "-q", "origin", "main")
        elif event == "merge":
            commit = run["outputs"]["commit"]
            git(self.work, "fetch", "-q", "origin", run["outputs"]["branch"])
            # A separate maintainer can land their own policy first. Resolve the add/add
            # conflict in favor of the reviewed proposal, retaining both commits as ancestors.
            previous = git(self.work, "rev-parse", "main")
            git(self.work, "merge", "--no-edit", "-X", "theirs", commit)
            git(self.work, "merge-base", "--is-ancestor", previous, "main")
            git(self.work, "push", "-q", "origin", "main")
            git(self.origin, "merge-base", "--is-ancestor", commit, "main")
        elif self.example == "database":
            if event == "first":
                with closing(sqlite3.connect(self.db)) as db:
                    db.execute("CREATE TABLE marker (id INTEGER PRIMARY KEY)")
                    db.execute("INSERT INTO marker VALUES (17)")
                    db.commit()
            elif event == "second":
                self.binding.write_text(self.db.as_uri() + "?mode=ro")
        elif event == "first":
            self.deployed = self.release
        elif event == "second":
            self.healthy = self.release

    def facts(self):
        if self.example == "fix":
            present = subprocess.run(["git", "-C", self.origin, "cat-file", "-e", "main:SECURITY.md"],
                                     capture_output=True).returncode == 0
            return {"hasPolicy": present}
        if self.example == "database":
            if self.binding.exists():
                with closing(sqlite3.connect(self.binding.read_text(), uri=True)) as db:
                    return {"bound": db.execute("SELECT id FROM marker").fetchone() == (17,)}
            return {"bound": False}
        with urlopen(self.url + "/release", timeout=3) as deployment:
            with urlopen(self.url + "/health", timeout=3) as health:
                return {"release": deployment.read().decode(), "healthy": health.read().decode()}

    def proposals(self):
        # Enumerate the actual remote. Neither the refs nor their object IDs come from run.outputs.
        refs = git(self.origin, "for-each-ref", "--format=%(refname:strip=2) %(objectname)", "refs/heads")
        proposals = []
        for ref in refs.splitlines():
            branch, commit = ref.split(" ")
            if branch == "main":
                continue
            parent = git(self.origin, "rev-parse", commit + "^")
            files = []
            for change in git(self.origin, "diff", "--name-status", "--no-renames", parent, commit).splitlines():
                change_type, path = change.split("\t", 1)
                patch = git(self.origin, "diff", parent, commit, "--", path)
                content = subprocess.check_output(["git", "-C", self.origin, "show", f"{commit}:{path}"])
                files.append({"status": change_type, "path": path, "patch": patch, "content": content.decode()})
            def trailer(key):
                return git(self.origin, "show", "-s", f"--format=%(trailers:key={key},valueonly)", commit)
            proposals.append({"branch": branch, "commit": commit, "parent": parent, "files": files,
                              "run": trailer("Seikika-Run"), "requester": trailer("Requested-By")})
        return proposals

    def inspect(self, run):
        if self.example == "fix":
            proposals = self.proposals()
            active = next((p for p in proposals if run and p["run"] == run["id"]), None)
            landed = bool(active) and subprocess.run(
                ["git", "-C", self.origin, "merge-base", "--is-ancestor", active["commit"], "main"],
                capture_output=True).returncode == 0
            facts = self.facts()
            matches = facts["hasPolicy"] and subprocess.check_output(
                ["git", "-C", self.origin, "show", "main:SECURITY.md"]) == b"Contact security@checkout.example\n"
            return {**facts, "proposals": proposals, "proposalOnMain": landed, "baseMatches": matches,
                    "base": "origin/main", "baseCommit": git(self.origin, "rev-parse", "main")}
        if self.example == "database":
            return {**self.facts(), "databaseExists": self.db.exists()}
        return {**self.facts(), "requestedRelease": self.release}

    @contextmanager
    def serve(self):
        workload = self

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):
                if self.path != "/job":
                    self.send_error(404)
                    return
                effect = {"resource": self.headers["X-Resource"]}
                for field in ("class", "operation", "target"):
                    value = self.headers.get("X-" + field)
                    if value is not None:
                        effect[field] = value
                workload.receipts.append({"run": self.headers["X-Run-Id"], "effect": effect})
                workload.received.set()
                finished = workload.finish.wait(60)
                self.send_response(204 if finished and not workload.fail else 500)
                self.end_headers()

            def do_GET(self):
                if self.path == "/plan":
                    workload.plan_entered.set()
                    if not workload.plan_release.wait(10):
                        self.send_error(504)
                        return
                    resource = ({"resource": "payments", "target": workload.release} if workload.example == "rollback"
                                else {"resource": "checkout", "operation": "bind", "class": "small"})
                    response = json.dumps([resource])
                elif self.path == "/release":
                    response = workload.deployed
                elif self.path == "/health":
                    response = workload.healthy
                else:
                    self.send_error(404)
                    return
                self.send_response(200)
                self.end_headers()
                try:
                    self.wfile.write(response.encode())
                except (BrokenPipeError, ConnectionResetError):
                    # The crash history intentionally kills the waiting preview process.
                    pass

            def log_message(self, *_args):
                pass

        with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as srv:
            self.url = f"http://127.0.0.1:{srv.server_port}"
            thread = threading.Thread(target=srv.serve_forever, daemon=True)
            thread.start()
            try:
                yield
            finally:
                self.finish.set()
                srv.shutdown()
                thread.join()

    def manifest(self, two_reviewers=False):
        git_change = self.example == "fix"
        kind = "Repo" if git_change else "Service"
        name = "payments" if self.example == "rollback" else "checkout"
        self.entity = f"{kind.lower()}:{name}"
        condition = {"database": "entity.bound", "fix": "entity.hasPolicy",
                     "rollback": "entity.release == inputs.release && entity.healthy == inputs.release"}[self.example]
        headers = {
            "fix": "-H 'X-Resource: checkout'",
            "database": "-H 'X-Resource: checkout' -H 'X-Operation: bind' -H 'X-Class: small'",
            "rollback": '-H "X-Resource: payments" -H "X-Target: $SEIKIKA_INPUT_RELEASE"',
        }[self.example]
        post = ('curl -fsS -X POST -H "X-Run-Id: $SEIKIKA_RUN_ID" ' + headers + " " + shlex.quote(self.url + "/job"))
        if git_change:
            command = ('if [ "$SEIKIKA_PHASE" = run ]; then ' + post + ' || exit 7; fi; '
                       "printf '%s\\n' 'Contact security@checkout.example' > SECURITY.md")
            executor = {"type": "change", "run": command, "base": "main", "review": False}
        else:
            command = ('if [ "$SEIKIKA_PHASE" = preview ]; then curl -fsS ' +
                       shlex.quote(self.url + "/plan") + "; else " + post + " || exit 7; fi")
            executor = {"type": "command", "preview": True, "run": command}
        inputs = {"type": "object", "properties": {}}
        if self.example == "rollback":
            inputs["properties"] = {"release": {"type": "string"}}
            inputs["required"] = ["release"]
        fields = {"release": "string", "healthy": "string", "bound": "boolean", "hasPolicy": "boolean"}
        manifest = {
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "replay", "owner": "group:platform", "seikika": "0.1"},
            "connectors": [{"name": "records", "package": "fixture", "runtime": "remote", "records": [kind.lower()]}],
            "kinds": [{"name": kind, "identityFrom": ["connector:records"], "sources": {"default": ["connector:records"]},
                       "fields": {k: {"type": v} for k, v in fields.items()},
                       "map": [{"from": f"records/{kind.lower()}", "id": f"'{kind.lower()}:' + record.name",
                                "set": "record.facts"}]}],
            "actions": [{"name": self.example, "kind": kind, "description": "Replay " + self.example,
                         "inputs": inputs, "executor": executor,
                         "expect": {"postcondition": condition, "within": "30s"},
                         **({"approval": "['user:bob', 'user:carol']" if two_reviewers else "['user:bob']"} if self.example != "database" else {})}],
        }
        (self.work / "seikika.yaml").write_text(json.dumps(manifest))
