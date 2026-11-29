# Reproduce the lifecycle comparison

From a checkout containing the results, run the following with Python 3.12+ on Linux. Replay verifies the frozen registration, the original evaluator's custody checks, both release bindings on each review, and the published scores. It reads the recorded releases and reader handoffs. No model calls are made.

```sh
python3 experiments/standard-lifecycle/trial/replay.py --check
```

The ZIP contains the unveiled private bank, registration, original role timing and sealed files, saved model usage and shell receipts, and independent review judgments. The private bank was designed after the public calibration. It is now public. Review verdicts remain human- or agent-authored inputs to the replay.

## Repeat with fresh participants

Use the frozen coordinator and the participant harness bound by the registration digest. Pin an independently labeled replacement bank before allocating roles. Use the Linux Python image digest and model ID in the registration. The host needs Python 3.12, a working local Docker daemon, Git at /usr/bin/git, and Workers AI inference access for the model. Only the host talks to Workers AI. The participants' shell runs with no network, a read-only image, and a writable phase-specific /work directory.

For the Seikika arm, download the x86_64 GNU Linux CLI, workspace connector, and runner connector archives from the v0.2.1 GitHub release. Verify the published SHA-256 files. Place the three matching executables under TOOLS/bin. Put the contents of docs/design/packages.md, docs/design/repo-portals.md, and examples/repo-portal-starter/seikika.yaml from tag v0.2.1 under TOOLS/docs with their original basenames. The participant harness mounts those directories read-only for the Seikika arm.

Prepare a new private absolute directory ROOT with bank.json and settings.json. The settings include the revision, harness digest, model, role limits, tools, and independent reviewer. Register the pairs, retain the printed commitment outside ROOT, then dispatch from this directory:

```sh
python3 ../compare.py register ROOT/bank.json ROOT/settings.json ROOT/registration
python3 dispatch.py ROOT TOOLS
```

The dispatcher preserves each maintainer's and each reader's own model conversation between releases and gives each role only its permitted packet. Model generations and service latency vary. Files under ROOT/reports initially have no independent release judgments. Give a separate assessor the anonymized sealed releases, first-release reader handoffs, release digests and the review rubric. Keep the allocation and grader key private until the review is sealed. Run the original grade and compare commands with those reviews. The shipped replay uses the commitment for the published run.
