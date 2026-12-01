# Inspect or replay the discovery trial

The two ordinary repositories both start at `7d94674ca036dca502eb55485e90aa558b46e504`. A single change in case L removes the `rule-quality` rubric from the resolved catalog; its preceding assessment files remain on disk. Case R uses the intact checkout. Setup and CLI inputs are the same as the catalog-advice experiment. Use the instructions for creating its two disposable worktrees. [Checkout and CLI preparation](../catalog-advice/README.md#recreate-the-missing-rubric-case)

The original CLI was built at `ada6aa35f44a963a2fa9e8ee0bb95ed2d9de35da`, whose Git tree matches the catalog commit. The archive contains all eight original prompt envelopes under `prompts/`; their exact bytes hash to the entries in `assignment.json`.

With those worktrees and a CLI built from that source tree, run the following from this directory. Set the paths to the two prepared checkout roots and the executable. Use a new session directory each time.

```sh
sha256sum -c frozen.sha256
python3 setup.py /tmp/new-discovery-session "$removed_repo" "$intact_repo" "$cli"
DISCOVERY_SESSION=/tmp/new-discovery-session python3 desk.py zinnia 'ls .seikika'
DISCOVERY_SESSION=/tmp/new-discovery-session python3 desk.py anise 'catalog-evidence | jq ".scope"'
```

`setup.py` installs a local wrapper for the treatment only, so the operator can run the collector from their checkout. It defaults to the same portal, package and reviews directory given to both groups. The operator chooses what to inspect. The wrapper performs most of its work before an operator filters the JSON with shell tools. This measures a preconfigured tool; installing it and linking available reviews to a new portal are outside the trial.

The desk is instrumentation for trusted synthetic reviewers. The working directory, prompt and access instructions bound the study. The desk runs a shell under the caller's normal permissions. It is unsuitable as an isolation boundary for external participants. Participants get up to eight sequential commands, 45 seconds per command and at most 7,000 characters of command output before the exit marker. Reusing an earlier tool result is allowed. An exit code of 141 is common for a successful search truncated by `head` with `pipefail`; a nonzero exit does not by itself mean a seat failed. Character counts cover the returned payload including the exit marker. Shell calls may contain several searches, so call counts and wall time are descriptive.

Operator responses and human-readable decisions are in the trial directory. To replay the mechanical search table without a model, extract the supplied ledgers, copy assignment.json into their root and run summarize.py on that directory.
