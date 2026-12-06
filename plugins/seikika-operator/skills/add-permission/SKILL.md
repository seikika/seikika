---
name: add-permission
description: Change who can see or do what in a Seikika portal. Edits the OpenFGA model and its .fga.yaml tests, the tuples derived from catalog data, and CODEOWNERS-backed ownership. Use when changing permissions, roles, access control, ReBAC, OpenFGA models or fga.yaml tests.
metadata:
  status: pre-release
---

# Change permissions

The manifest's `authz` block names one model file (`model`), its tests (`tests`) and the tuple
derivations (`tuples`). Read it before editing.

1. **Write the tests first:**
   - **Model:** in the `.fga.yaml` file that `authz.tests` lists, add `check` and `list_objects`
     assertions for each relation you add. Keep it in the same directory as the model, because
     `fga model test` refuses a `model_file` with `../`. `seikika test` evaluates `check` and
     `list_objects` only. A `list_users` assertion is evaluated by `fga model test` alone.
   - **Derivation:** connector fixtures under `fixtures/` with the catalog data your `authz.tuples`
     entry reads (`kind` plus an `emit` CEL expression, or `static` tuples).
   - **Surfaces:** what two principals read through the API, checked against a local server (step 5).
2. **Edit the model in place.** Seikika compiles one OpenFGA 1.1 file. `module`, `extend type` and
   `condition` are rejected ("modular models are not supported yet"). Ownership claims only count
   when CODEOWNERS backs them; the core adds that tuple itself, so don't emit it from `tuples`.
3. **Run** `seikika test <portal>`. It runs the fixture expectations and the `.fga.yaml` suite through
   OpenFGA (set `SEIKIKA_OPENFGA_BIN` to the `openfga` binary). Run `fga model test --tests <file>`
   as well when the suite has `list_users` assertions.
4. **Run** `seikika plan <portal> --base <base-manifest>`. Write the base revision's manifest into the
   portal directory first, for example `git show main:seikika.yaml > seikika.base.yaml`, so its
   `include` paths resolve, and delete it afterwards. Read the **Access** section: every tuple gained
   or lost. Put the plan in the pull request and name the principals who lose access. Seikika has no
   gate for a large loss yet, so the owner's review of that list is the check.
5. **Check the surfaces:** `seikika serve <portal> --fixtures --listen 127.0.0.1:8081`, then
   `seikika get <id> --url http://127.0.0.1:8081 --as <user>` for a principal who should see the
   change and one who shouldn't.

From a Seikika source checkout with `openfga` and `fga` installed, run the
reference portal's checks:

```sh
SEIKIKA_OPENFGA_BIN="$(command -v openfga)" seikika test examples/reference-portal
(cd examples/reference-portal && fga model test --tests authz/model.fga.yaml)
```

Never edit a `.fga.yaml` assertion just to make a failing model pass. Change the model, or say why the
expected access was wrong.
