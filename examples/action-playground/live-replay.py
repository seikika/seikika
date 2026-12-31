#!/usr/bin/env python3
"""Replay hidden histories over served REST endpoints, then compare the site's WASM adapter.

Requires the built CLI, rules.wasm, Git, curl, Python and Node. --slow additionally waits
on the real 10-minute token lifetime. Optional --record writes the actual HTTP observations.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import threading
import time

import recovery_histories
from replay_workload import Target

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
spec = importlib.util.spec_from_file_location("action_helpers", ROOT / "scripts/action-durability-acceptance.py")
api = importlib.util.module_from_spec(spec)
spec.loader.exec_module(api)


def publish(portal, target):
    facts = target.facts()
    kind, name = target.entity.split(":")
    version = api.expect(portal, "/v1/ingest", 202, [{
        "type": "record", "kind": kind, "externalId": target.entity, "data": {"name": name, "facts": facts},
    }])["input_version"]
    entity = api.expect(portal, f"/v1/entities/{target.entity}?min_snapshot={version}", 200)
    assert all(entity["fields"][k] == v for k, v in facts.items()), entity
    snapshot = api.expect(portal, f"/v1/snapshot?min_snapshot={version}", 200)["snapshot"]
    return {"entity": target.entity, "snapshot": snapshot, "facts": facts, "requestedRelease": target.release}


def execute(binary, case, postgres=None):
    example = case["example"]
    with TemporaryDirectory(prefix="seikika-live-replay-") as directory:
        work = Path(directory) / "checkout"
        work.mkdir()
        target = Target(work, example)
        environ = recovery_histories.local_pg_env() if postgres else None
        with target.serve(), recovery_histories.case_database(postgres) as database:
            target.manifest(two_reviewers="boundary" in case or case.get("model", False))
            with ExitStack() as processes:
                def restart():
                    # Closing this context SIGKILLs our process group and waits for its exit.
                    processes.close()
                    return processes.enter_context(api.server(binary, database, work, "portal", environ=environ))
                return drive(restart(), target, case, restart)


def drive(portal, target, case, restart):
    accepted, token, submission = None, None, None
    action = "/v1/actions/" + target.example
    checkpoints, admitted = [], set()
    publication = publish(portal, target)
    swap_reviewers = False
    for event in case["events"]:
        if event == "preview":
            swap_reviewers = False
        if swap_reviewers:
            event = {"approve": "carol", "carol": "approve"}.get(event, event)
        path = "/v1/runs/" + accepted["id"] if accepted else ""
        status, response = None, {}
        preview_effects, concurrent = None, []
        inputs = {"entity": target.entity, "inputs": {"release": target.release} if target.example == "rollback" else {}}
        if event == "preview":
            accepted = None
            target.received.clear()
            target.finish.clear()
            target.fail = False
            publication = publish(portal, target)
            status, response = api.request(portal, action + "/previews", inputs)
            assert status == 200 and response["confirm_token"], response
            token = response["confirm_token"]
            preview_effects = response["effects"]
        elif event == "wait":
            time.sleep(601)
        elif event in ("submit", "duplicate"):
            if event == "submit":
                submission = {**inputs, "confirm_token": token}
            assert submission is not None, "duplicate requires an earlier submission"
            status, response = api.request(portal, action + "/runs", submission)
            if status == 202:
                accepted = response
                assert accepted["id"] not in admitted, "a new confirmation reused a run ID"
                admitted.add(accepted["id"])
        elif event == "crash":
            portal = restart()
            # The external records connector publishes its facts to the replacement portal.
            publication = publish(portal, target)
        elif event.startswith("cut-"):
            target.plan_entered.clear()
            target.plan_release.clear()
            original = portal

            def interrupt():
                nonlocal portal
                assert target.plan_entered.wait(5), "final reviewer never reached re-preparation"
                assert len(api.expect(original, path, 200)["approval"]["approved_by"]) == 1
                assert all(receipt["run"] != accepted["id"] for receipt in target.receipts), target.receipts
                portal = restart()

            try:
                concurrent = recovery_histories.approve_together(api.request, original, path, event, interrupt)
            finally:
                target.plan_release.set()
            if case.get("model"):
                # A real race can choose the opposite winner to the BFS representative.
                # Rename the two symmetric reviewers for subsequent calls on this run.
                ack, = (call["actor"] for call in concurrent if call.get("http") == 200)
                swap_reviewers = ack != ("bob" if event == "cut-bob-first" else "carol")
            publication = publish(portal, target)
        elif event.startswith("race-"):
            concurrent = recovery_histories.approve_together(api.request, portal, path, event)
            assert target.received.wait(8), concurrent
        elif event in ("approve", "carol", "self", "reject"):
            status, response = api.request(portal, path + "/approvals",
                                           {"decision": "reject" if event == "reject" else "approve"},
                                           user={"self": "ann", "carol": "carol"}.get(event, "bob"))
        elif event == "cancel":
            status, response = api.request(portal, path + "/cancel", {})
        elif event in ("first", "second", "manual", "merge", "edit"):
            target.mutate(event, api.expect(portal, path, 200) if path else None)
        elif event in ("finish", "fail"):
            assert target.received.is_set(), "executor never reached the workload"
            target.fail = event == "fail"
            target.finish.set()
        elif event == "refresh":
            publication = publish(portal, target)
            status, response = api.request(portal, path + "/verify", {})
        elif event == "timeout":
            deadline = time.monotonic() + 40
            while time.monotonic() < deadline:
                if api.expect(portal, path, 200)["state"] == "failed":
                    break
                time.sleep(0.15)
            else:
                raise AssertionError("native verification did not expire")
        else:
            raise ValueError(event)

        if event in ("submit", "approve", "carol") and response.get("state") in ("confirmed", "approved"):
            assert target.received.wait(8), (event, response)
        if event in ("fail", "finish"):
            api.wait(lambda: api.expect(portal, path, 200)["state"] not in ("approved", "confirmed"),
                     "native executor did not publish its outcome")
        if accepted:
            path = "/v1/runs/" + accepted["id"]
            # The command runner holds its lease while verifying. It saves its journal when the
            # command ends, and again when the run ends. At its final checkpoint require that last
            # save, then correlate earlier events with this run ID and the actual executor receipt.
            model_still_verifying = case.get("model") and (
                publication["facts"]["release"] != target.release or publication["facts"]["healthy"] != target.release
            )
            # A target that was healthy before the action needs no refresh: its run ends after `finish`.
            ends = event == "refresh" or (event == "finish" and case.get("model"))
            if ends and target.example != "fix" and not model_still_verifying and (
                len(checkpoints) == len(case["events"]) - 1 or "boundary" in case or case.get("model")
            ):
                api.wait(lambda: api.expect(portal, path, 200)["state"] not in ("approved", "confirmed", "verifying"),
                         "native command did not store its final journal")
            current = api.expect(portal, path, 200)
        else:
            current = None
        listed = api.expect(portal, "/v1/runs", 200)["runs"]
        assert {r["id"] for r in listed} == admitted, "portal admitted an uncorrelated run"
        assert all(receipt["run"] in admitted for receipt in target.receipts), target.receipts
        checkpoints.append({"event": event, "http": status, "rejection": response.get("code"),
                            "run": current, "receipts": list(target.receipts), "publication": publication,
                            "world": target.inspect(current), "previewEffects": preview_effects, "concurrent": concurrent})
    journals = {rid: api.expect(portal, "/v1/runs/" + rid, 200) for rid in admitted}
    if "boundary" in case:
        recovery_histories.check_outcome(case, checkpoints, journals)
    return {**case, "events": [cp["event"] for cp in checkpoints], "checkpoints": checkpoints, "runs": journals}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/seikika")
    parser.add_argument("--postgres", metavar="LOCAL_ADMIN_URL", help="create a temporary database per history via psql")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--model-history", metavar="JSON_EVENTS", help="replay a single shortest model counterexample on both hosts")
    group.add_argument("--model-only", action="store_true", help="run shortest BFS witnesses for the two-reviewer contract")
    group.add_argument("--recovery-only", action="store_true", help="run just the generated crash/race/retry matrix")
    parser.add_argument("--slow", action="store_true", help="include the authentic 601-second expiry history")
    parser.add_argument("--case", action="append", help="limit to a named history (repeatable)")
    parser.add_argument("--record", type=Path, help="save native evidence as JSON")
    args = parser.parse_args()
    # Like the M5 acceptance suite, use only the disposable repository's Git configuration.
    os.environ.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
    model_only = args.model_only or args.model_history is not None
    histories = [] if args.recovery_only or model_only else json.loads((HERE / "histories.json").read_text())
    if not model_only:
        histories.extend(recovery_histories.histories())
    if not args.recovery_only:
        model = ["node", HERE / "check-rollback-model.mjs", "--histories"]
        if args.model_history is not None:
            model += ["--replay", args.model_history]
        histories.extend(json.loads(subprocess.check_output(model)))
    histories = [h for h in histories if (args.slow or "wait" not in h["events"])
                 and (not args.case or h["name"] in args.case)]
    assert histories, "no histories selected"
    # Slow histories spend most of their time waiting on deliberately real wall clocks.
    histories.sort(key=lambda h: ("wait" not in h["events"], "timeout" not in h["events"]))
    with ThreadPoolExecutor(3) as pool:
        traces = list(pool.map(lambda h: execute(args.binary.resolve(), h, args.postgres), histories))
    data = json.dumps(traces)
    if args.record:
        args.record.write_text(data)
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler,
                                                       directory=ROOT / "npm/site/public")) as assets:
        thread = threading.Thread(target=assets.serve_forever, daemon=True)
        thread.start()
        try:
            url = f"http://127.0.0.1:{assets.server_port}/action-playground/"
            subprocess.run(["node", HERE / "live-replay.mjs", url], input=data, text=True, check=True)
        finally:
            assets.shutdown()
            thread.join()


if __name__ == "__main__":
    main()
