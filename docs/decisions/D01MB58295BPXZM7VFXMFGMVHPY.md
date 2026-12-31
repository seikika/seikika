---
id: D01MB58295BPXZM7VFXMFGMVHPY
decided: 2026-12-31T05:20:00Z
---

# Let a token that only reads use the agent tools that only read

## Context and Problem Statement

Owner: group:maintainers. A token with the `read` scope reads the catalog over `/v1` and was refused at
`/mcp`. The CLI's read commands call MCP tools, so `seikika get` and `seikika query` answered 403 to the token
that our API page recommends for scripts that only read. Agents in a benchmark met this. The way out was a token
without a limit, which can also run actions.

## Considered Options

- **Keep the refusal and document it.** People then use wider tokens than they need.
- **Move the CLI to `/v1`.** The Markdown output is made by the tools, so the CLI would need a second copy of it.
  Agents would still need a wide token.
- **Let the scope into `/mcp` and check each tool call.** Chosen.

## Decision Outcome

The `read` scope allows `POST /mcp`. A tool reaches the catalog only by making a `/v1` request with the caller's
own credential, and the scope is checked again on that request. A tool that reads therefore gives what `/v1` gives
the same token. `preview_action`, `run_action`, `get_run` and `record_standard_decision` get
`insufficient-scope`, because `/v1` refuses the token their requests. `report:read` still opens the report and nothing
else.

## Consequences

- Tokens with the `read` scope that exist already can use the agent tools after an upgrade. They read nothing new.
- A surface's credential has the same scope, so it can use these tools too.
- A tool that reached the state of the server without a `/v1` request would escape the check. The test below
  calls every tool and compares the refused ones with this list.

## Confirmation

`a_token_that_only_reads_uses_the_tools_that_only_read` in `crates/seikika-serve/tests/api_behaviors.rs`.
Reopen this when a tool needs more than `/v1` offers.
