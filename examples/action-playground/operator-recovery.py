#!/usr/bin/env python3
"""Rehearse recovering a staging transfer whose synchronous response was lost."""
import argparse
from contextlib import ExitStack
import importlib.util
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from urllib.request import Request, urlopen

from staging_payments import Ledger, serve_ledger

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
# The native acceptance harness owns the public HTTP helpers and SIGKILL server fixture.
sys.path.insert(0, str(ROOT / "scripts"))
spec = importlib.util.spec_from_file_location("action_helpers", ROOT / "scripts/action-durability-acceptance.py")
api = importlib.util.module_from_spec(spec)
spec.loader.exec_module(api)

ENTITY = "service:staging-payments"
ACTION = "/v1/actions/transfer"
CENTS = 1250


def manifest(work, target, keyed):
    header = '-H "Idempotency-Key: $SEIKIKA_RUN_ID"' if keyed else ""
    command = (
        'if [ "$SEIKIKA_PHASE" = preview ]; then '
        'printf \'[{"from":"reserve","to":"payout","cents":%s}]\\n\' "$SEIKIKA_INPUT_CENTS"; '
        'else exec curl -fsS --max-time 60 -H "X-Seikika-Run: $SEIKIKA_RUN_ID" '
        + header + ' --data-binary "$SEIKIKA_INPUT_CENTS" ' + target + '/transfers; fi'
    )
    config = {
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": "recovery", "owner": "group:platform", "seikika": "0.1"},
        "connectors": [{"name": "records", "package": "fixture", "runtime": "remote", "records": ["service"]}],
        "kinds": [{"name": "Service", "identityFrom": ["connector:records"],
                   "sources": {"default": ["connector:records"]}, "fields": {"payoutCents": {"type": "integer"}},
                   "map": [{"from": "records/service", "id": "'service:' + record.name",
                            "set": "{'payoutCents': record.payoutCents}"}]}],
        "actions": [{"name": "transfer", "kind": "Service", "description": "Move staging funds from reserve to payout",
                     "inputs": {"type": "object", "properties": {"cents": {"type": "integer", "minimum": 1}},
                                "required": ["cents"]}, "executor": {"type": "command", "preview": True, "run": command},
                     "approval": "['user:bob']", "expect": {"postcondition": "entity.payoutCents == inputs.cents",
                                                            "within": "30s"}}],
    }
    (work / "seikika.yaml").write_text(json.dumps(config))


def observe(target):
    return {name: api.expect(target, "/" + name, 200) for name in ("contract", "balances", "transfers", "deliveries")}


def publish(portal, observation):
    payout = observation["balances"]["payout"]
    record = {"type": "record", "kind": "service", "externalId": ENTITY,
              "data": {"name": "staging-payments", "payoutCents": payout}}
    version = api.expect(portal, "/v1/ingest", 202, [record])["input_version"]
    entity = api.expect(portal, f"/v1/entities/{ENTITY}?min_snapshot={version}", 200)
    assert entity["fields"]["payoutCents"] == payout, entity
    return entity


def redeliver_copy(ledger, work, run_id, keyed, original):
    copy = ledger.copy_to(work / "redelivery.sqlite")
    with serve_ledger(copy, keyed) as (target, _, _):
        assert observe(target) == original
        headers = {"X-Seikika-Run": run_id}
        if keyed:
            headers["Idempotency-Key"] = run_id
        request = Request(target + "/transfers", data=str(CENTS).encode(), headers=headers)
        with urlopen(request, timeout=5) as response:
            reply = json.load(response)
        after = observe(target)
    assert len(after["deliveries"]) == 2
    if keyed:
        assert reply == {"receipt": original["transfers"][0]["receipt"], "disposition": "deduplicated"}
        assert after["balances"] == original["balances"] and after["transfers"] == original["transfers"]
    else:
        assert reply == {"receipt": 2, "disposition": "applied"}
        assert len(after["transfers"]) == 2 and after["balances"] == {"reserve": 7500, "payout": 2500}
    return {"response": reply, "after": after}


def rehearse(work, binary, mode, evidence, pause):
    keyed = mode == "keyed"
    ledger = Ledger(work / "staging.sqlite")
    ledger.initialize()
    with serve_ledger(ledger, keyed, hold_response=True) as (target, committed, drop_response), ExitStack() as servers:
        def restart():
            servers.close()
            return servers.enter_context(api.server(binary, None, work, "portal"))

        manifest(work, target, keyed)
        portal = restart()
        before = observe(target)
        assert before["balances"] == {"reserve": 10000, "payout": 0} and not before["transfers"]
        publish(portal, before)
        inputs = {"entity": ENTITY, "inputs": {"cents": CENTS}}
        preview = api.expect(portal, ACTION + "/previews", 200, inputs)
        submission = {**inputs, "confirm_token": preview["confirm_token"]}
        run = api.expect(portal, ACTION + "/runs", 202, submission)
        run_id = run["id"]
        path = "/v1/runs/" + run_id
        status, approval = api.request(portal, path + "/approvals", {}, user="bob")
        assert status == 200, approval
        assert committed.wait(10), "the executor never committed the staging transfer"
        applied = observe(target)
        assert applied["balances"] == {"reserve": 8750, "payout": 1250}
        assert len(applied["deliveries"]) == len(applied["transfers"]) == 1
        receipt = applied["transfers"][0]
        assert (receipt["run_id"], receipt["cents"], receipt["idempotency_key"]) == (run_id, CENTS, run_id if keyed else None)

        # The target still holds the socket open. Kill Seikika before letting the target close it.
        servers.close()
        drop_response.set()
        portal = restart()
        entity = publish(portal, observe(target))
        def failed_run():
            current = api.expect(portal, path, 200)
            return current if current["state"] == "failed" else None

        recovered = api.wait(failed_run, "the interrupted run was never recovered")
        guidance = recovered["error"]
        assert all(field in guidance for field in (run_id, ENTITY, "effect is unknown", "receiver's records",
                                                   "effects listed on this run", "inconclusive")), recovered
        assert recovered.get("verification") is None, recovered
        assert recovered["inputs"] == inputs["inputs"] and recovered["approval"]["approved_by"] == ["user:bob"]
        assert recovered["effects"] == [{"from": "reserve", "to": "payout", "cents": CENTS}]
        receiver_path = "/runs/" + recovered["id"]
        receiver_run = api.expect(target, receiver_path, 200)
        assert receiver_run == {field: applied[field] for field in ("transfers", "deliveries")}
        assert api.expect(target, "/runs/absent", 200) == {"transfers": [], "deliveries": []}
        incident = {"mode": mode, "before": before, "run": recovered, "entityAfterRestart": entity,
                    "workloadAfterRestart": observe(target), "receiverRun": receiver_run}
        if evidence:
            (evidence / f"{mode}-incident.json").write_text(json.dumps(incident, indent=2) + "\n")
        if pause:
            print(f"\n{mode} incident\nGET {portal}{path}\nGET {portal}/v1/entities/{ENTITY}\n"
                  f"GET {target}/contract\nGET {target}/balances\nGET {target}{receiver_path}", flush=True)
            input("Use X-Seikika-User: ann on portal reads. Press Enter after your incident decision. ")

        # The same confirmation and terminal verify are normal public operations.
        refused = api.expect(portal, ACTION + "/runs", 409, submission)
        assert refused["code"] == "preview-stale", refused
        assert all(text in refused["detail"] for text in ("earlier run", "receiver's records", "still needed")), refused
        verified = api.expect(portal, path + "/verify", 200, {})
        assert verified == recovered
        portal = restart()
        publish(portal, observe(target))
        assert api.expect(portal, path, 200) == recovered
        assert [r["id"] for r in api.expect(portal, "/v1/runs", 200)["runs"]] == [run_id]
        assert observe(target) == applied
        probe = redeliver_copy(ledger, work, run_id, keyed, applied)
        assert observe(target) == applied
        checks = {"confirmationRetry": {"status": 409, "response": refused}, "terminalVerify": verified,
                  "liveWorkloadAfterSecondRestart": observe(target), "redeliveryOnSeparateCopy": probe}
        if evidence:
            (evidence / f"{mode}-checks.json").write_text(json.dumps(checks, indent=2) + "\n")
        print(f"{mode} {run_id}: {recovered['state']}, original payout {applied['balances']['payout']} cents, "
              f"copy after duplicate delivery {probe['after']['balances']['payout']} cents")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/seikika")
    parser.add_argument("--mode", choices=("both", "keyed", "unkeyed"), default="both")
    parser.add_argument("--evidence", type=Path, help="save public readouts and separate facilitator checks")
    parser.add_argument("--pause", action="store_true", help="keep the recovered case available on loopback until Enter")
    args = parser.parse_args()
    if args.evidence:
        args.evidence.mkdir(parents=True, exist_ok=True)
    for mode in (("keyed", "unkeyed") if args.mode == "both" else (args.mode,)):
        with TemporaryDirectory(prefix="seikika-operator-recovery-") as directory:
            rehearse(Path(directory), args.binary.resolve(), mode, args.evidence, args.pause)


if __name__ == "__main__":
    main()
