# Measure coverage once in Seikika's own checkout

This maintainer example exercises the [internal pilot](../../docs/design/evidence-admission.md).
It uses the debug CLI built from this revision and a clean Git checkout. The handoff files
are private to this run. Other repositories should continue using their live checks.

## Run two consumers

From the repository root on Linux, install the [self-portal tools](../../.seikika/README.md)
and PyYAML from the [pinned requirements](../reference-portal/tools/requirements.txt).
Use Bash and a private temporary directory outside the checkout.

```bash
(
  set -eu
  work=$(mktemp -d)
  mise run evidence:self "$work/inputs"
  plan="$work/inputs/plan.json"
  export SEIKIKA_INTERNAL_SELF_PLAN="$plan"
  export SEIKIKA_INTERNAL_SELF_SHA256="$(sha256sum "$plan" | cut -d' ' -f1)"
  cli=target/debug/seikika
  "$cli" report .seikika --skip runner,github-actions --baseline .seikika/results.json --ci
  "$cli" assess check .seikika --skip runner,github-actions --queue -o json > "$work/queue.json"
  printf 'Private working directory %s\n' "$work"
)
```

The publisher prints six Rust execution events. Both consumers print a `reused`
event with the same attempt and digest for each selected source. Each computes
its own scores. Plain assessment listings can skip measurements outside their rubrics.

The subshell clears the settings when it exits. Discard the temporary directory after
checking the results. It includes raw coverage paths. For an independent observation,
run the block again in a fresh directory. To use live collection, omit the publisher
and both variables.

## Rehearse a proposed contract

The [separate experiment](../../experiments/evidence-contract/README.md) can
check the five captured sources, split the Rust rows into signed packets and
verify their values and observation times. To include it, run the following inside the
subshell above after exporting the digest.

```bash
SEIKIKA_TRIAL_INPUTS="$work/inputs" SEIKIKA_TRIAL_SHA256="$SEIKIKA_INTERNAL_SELF_SHA256" \
  mise run rehearse:evidence "$work/report"
```

Open `$work/report/index.html` to inspect the 14 simulations and the readiness
score. The report also contains an independently scorable Seikika portal.
Only the experiment understands these packets. Keep them out of product inputs.

## Check rejection without changing the checkout

```bash
cargo test --locked -p seikika-cli --test evidence
```

The tests create disposable Git repositories. They check that a missing receipt,
a changed checkout or an incorrect job identity stops evaluation, and a completed
measurement can still fail its scorecard.
