---
title: Fixture sensitivity
description: Find rule changes that a portal’s fixture assertions miss and check the repair.
sidebar:
  label: Overview
  order: 1
---

A fixture can reach Gold while a rule changes underneath it. The
`fixture-sensitivity` package scores each deliberate edit to a rule.
It checks whether a fixture changes decision and whether an assertion
in that fixture set rejects the change.

## Run a live check

Use a [source checkout](https://github.com/seikika/seikika) with Rust,
Python 3, symbolic links and the matching Seikika CLI and
[Runner connector](/connectors/runner/) on PATH. From the checkout root,
build the example and run the small audit portal.

```sh
cargo build --locked -p seikika-cli --example adoption_mutations
export PATH="$PWD/target/debug/examples:$PATH"
seikika report examples/fixture-sensitivity -o json
```

Expect three Gold results for the file-size standard. The replay replaces
its check with each boolean constant and changes the inclusive limit to
a strict limit. It runs in memory and leaves the target portal unchanged.

## Check your own fixtures

Use the [package guide](https://github.com/seikika/seikika/tree/main/packages/fixture-sensitivity)
to include the scorecard in a separate audit portal. For a larger suite,
run the adapter outside the connector timeout. This example checks
Seikika’s own portal and exits with an error for any edit below Gold.

```sh
python3 packages/fixture-sensitivity/records.py --check .seikika
```

Start with an edit at Bronze. Look for the named subject in its fixture
set and assert the rule result directly. An evaluation error earns at
most Silver unless another assertion explicitly rejects the edit.

[Parameter reference](/packages/fixture-sensitivity/reference/) ·
[Worked example](/packages/fixture-sensitivity/example/)
