"""Compare the two operational playground examples with served actions and independent probes."""
import json
import threading
from uuid import uuid4
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.request import urlopen


def exercise_playground(binary, work, sql, server, expect, request, wait):
    # The workload fixture only runs on loopback. The command executor must reach it through
    # HTTP. Observations come from its read endpoint and a separate PostgreSQL connection.
    role = "playground_checkout_" + uuid4().hex
    # The disposable database owner acts as this unprivileged role for each workload read.
    sql(f"CREATE ROLE {role} NOLOGIN")
    requested = threading.Event()
    deployment = {"release": "v42", "healthy_release": "v42"}

    class Workload(BaseHTTPRequestHandler):
        def do_POST(self):
            if self.path == "/jobs/database":
                sql("CREATE TABLE IF NOT EXISTS playground_binding AS SELECT 17 AS marker")
                requested.set()
            elif self.path == "/jobs/rollback":
                requested.set()
            else:
                self.send_error(404)
                return
            self.send_response(204)
            self.end_headers()

        def do_GET(self):
            if self.path == "/checkout":
                as_workload = f"BEGIN; SET LOCAL ROLE {role}; "
                readable = sql(as_workload + "SELECT has_table_privilege(current_user, "
                               "to_regclass('playground_binding'), 'SELECT'); COMMIT") == "t"
                payload = {"bound": readable and sql(as_workload + "SELECT marker FROM playground_binding; COMMIT") == "17"}
            elif self.path == "/payments":
                payload = dict(deployment)
            else:
                self.send_error(404)
                return
            self.send_response(200)
            self.end_headers()
            self.wfile.write(json.dumps(payload).encode())

        def log_message(self, *_args):
            pass

    with ThreadingHTTPServer(("127.0.0.1", 0), Workload) as workload:
        thread = threading.Thread(target=workload.serve_forever, daemon=True)
        thread.start()
        origin = f"http://127.0.0.1:{workload.server_port}"
        try:
            cases = [("database", "checkout", "entity.bound"),
                     ("rollback", "payments", "entity.release == 'v41' && entity.healthy == 'v41'")]
            actions = [{
                "name": name + suffix, "kind": "Service", "description": "Exercise " + name,
                "inputs": {"type": "object", "properties": {}},
                "executor": {"type": "command", "run": f"curl -fsS -X POST {origin}/jobs/{name}"},
                "expect": {"postcondition": condition, "within": within},
                **({"approval": "['user:bob']"} if name == "rollback" else {}),
            } for name, _, condition in cases for suffix, within in [("-partial", "6s"), ("", "90s")]]
            manifest = {
                "apiVersion": "seikika.com/v1alpha1",
                "portal": {"name": "playground-test", "owner": "group:platform", "seikika": "0.1"},
                "connectors": [{"name": "records", "package": "fixture", "runtime": "remote", "records": ["service"]}],
                "kinds": [{"name": "Service", "identityFrom": ["connector:records"],
                           "sources": {"default": ["connector:records"]},
                           "fields": {"bound": {"type": "boolean"}, "release": {"type": "string"}, "healthy": {"type": "string"}},
                           "map": [{"from": "records/service", "id": "'service:' + record.name",
                                    "set": "record.facts"}]}],
                "actions": actions,
            }
            (work / "seikika.yaml").write_text(json.dumps(manifest))

            with server(binary, None, work, "playground") as portal:
                def publish(target):
                    with urlopen(origin + "/" + target, timeout=5) as response:
                        facts = json.load(response)
                    if target == "payments":
                        facts["healthy"] = facts.pop("healthy_release")
                    entity = "service:" + target
                    version = expect(portal, "/v1/ingest", 202, [{
                        "type": "record", "kind": "service", "externalId": entity,
                        "data": {"name": target, "facts": facts},
                    }])["input_version"]
                    data = expect(portal, f"/v1/entities/{entity}?min_snapshot={version}", 200)
                    assert all(data["fields"][k] == v for k, v in facts.items()), data
                    snapshot = expect(portal, f"/v1/snapshot?min_snapshot={version}", 200)["snapshot"]
                    return facts, snapshot

                for name, target, _ in cases:
                    inputs = {"entity": "service:" + target, "inputs": {}}
                    for partial in (True, False):
                        requested.clear()
                        publish(target)
                        path = "/v1/actions/" + name + ("-partial" if partial else "")
                        token = expect(portal, path + "/previews", 200, inputs)["confirm_token"]
                        run = expect(portal, path + "/runs", 202, {**inputs, "confirm_token": token})
                        run_path = "/v1/runs/" + run["id"]
                        if name == "rollback":
                            assert run["state"] == "awaiting_approval" and not requested.is_set()
                            status, decision = request(portal, run_path + "/approvals", {}, user="bob")
                            assert status == 200, decision
                        assert requested.wait(8), f"{name} did not reach the workload"
                        if name == "rollback":
                            deployment["release"] = "v41"
                        facts, snapshot = publish(target)
                        if name == "database":
                            assert facts == {"bound": False}, facts
                        else:
                            assert facts == {"release": "v41", "healthy": "v42"}, facts
                        if not partial:
                            if name == "database":
                                sql(f"GRANT SELECT ON playground_binding TO {role}")
                            else:
                                deployment["healthy_release"] = "v41"
                            _, snapshot = publish(target)
                        state = "failed" if partial else "succeeded"
                        wait(lambda: expect(portal, run_path, 200)["state"] == state, f"{name} did not reach {state}")
                        final = expect(portal, run_path, 200)
                        verification = final["verification"]
                        assert verification["held"] is (not partial) and verification["snapshot"] == snapshot, final
                        if partial:
                            assert "postcondition not met" in final["error"], final
                    print(f"PASS served {name}: incomplete evidence failed at deadline, complete evidence verified")
        finally:
            workload.shutdown()
            thread.join()
            sql(f"DROP OWNED BY {role}; DROP ROLE {role}")
