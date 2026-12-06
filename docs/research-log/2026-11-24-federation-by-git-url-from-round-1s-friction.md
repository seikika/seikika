---
date: 2026-11-24
pr: 86
commit: 768751b20f
---

# Federation by git URL, from round 1's friction

**Context:** `examples/federated-actions`

Round 1's first Seikika run spent about 30 of its 53 tool calls on glue: a workspace connector and `Portal` kind, a script to keep each child's checkout current, a generated signing key, the auth mode. D01M86J769VGE6K5FJJQ76EP4AA made each a default. `seikika validate` passes on `examples/federated-actions/git-org` and `minimal-repo/.seikika`. `scripts/m5-acceptance.sh` step 9 runs them end to end over local bare repositories: 16 actions from four children listed by git URL with no connector, kind or key declared; a request to a child that hasn't pinned the kept key exits 2 with the line to pin; after the pin is pushed, `add-code-of-conduct` previews its diff, waits for bob (exit 3; ann and carol exit 2), lands `CODE_OF_CONDUCT.md` with `Seikika-Run` and `Requested-By` trailers, and `--verify` names bob; a `pre-receive` hook that refuses fails the next run (exit 1) with the hook's message. The kept key file is mode 600. `skills-ref validate` (agentskills) passes on the `run`, `serve` and `seikika-authoring` skills
