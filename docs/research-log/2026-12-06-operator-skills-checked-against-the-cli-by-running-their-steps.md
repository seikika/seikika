---
date: 2026-12-06
---

# Operator skills checked against the CLI by running their steps

- Follows [the run that settled what skill-quality readers split on](2026-12-06-running-the-commands-settles-what-skill-quality-readers-split-on.md).
  `add-permission`, `add-scorecard`, `plan`, `review-plan` and `seikika-authoring` described designed
  features as if they were built. Each claim below was checked by running it on this branch's build,
  with OpenFGA 1.22.1 and the fga CLI 0.8.2 installed at the `mise.toml` pins.
- **Not built, removed from the skills:**
  - The `authzLoss` gate and plan gates in general.
  - The "Declassifications" section and the notification estimates.
  - The rule keys `remediation`, `applies_if`, `stale_after` and `declassify`. Adding `remediation`
    to a rule makes `seikika validate` fail with "Additional properties are not allowed".
  - Modular models: a model starting with `module` fails `seikika test` with "modular models are not
    supported yet", so "prefer `extend type` in your own module" could not be followed.
- **Built, and now how the skills say to do it:**
  - `seikika plan PORTAL --base seikika.base.yaml`, with the base manifest written by `git show` into the
    portal directory so its includes resolve. On a copy of the reference portal, changing one rule
    and dropping one tuple derivation printed a Scorecards row and an Access section with five lost
    tuples. `--local` is optional.
  - `seikika test` runs the `.fga.yaml` suite through OpenFGA (16 of 16 checks, 3 of 3
    `list_objects`). It evaluates `check` and `list_objects` only, and only `fga model test`
    evaluates `list_users`.
  - `fga model test` refuses a `model_file` with `../` ("path escapes from parent").
  - `seikika serve --fixtures` then `seikika get --as USER` reads one entity as two principals. Without
    an identity the server answers 401.
- Every fenced example in the five skills ran as written. `skills-ref validate` (0.1.1) passes all
  five, and the ratchet shows no regression in `maintainer-skill`.
