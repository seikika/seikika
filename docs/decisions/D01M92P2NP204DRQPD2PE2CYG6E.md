---
id: D01M92P2NP204DRQPD2PE2CYG6E
decided: 2026-12-05T09:00:00Z
---

# The connector control channel's rules run without I/O, and close the gaps a sandbox exposed

## Context and Problem Statement

This amends [connector control](./D01M7V9MT880000000000000000.md) (D48) and builds on the
[box and the tools](./D01M7ZRAJT47W11X5X3FEJ6QTX8.md). The design is
[connector-control.md](../design/connector-control.md) §5 and §8.

**Problem.** To show the connector protocol in the browser with real Seikika code, we first had to
know what that code does. Reading `hub.rs`, `sdk.rs` and `connectors.rs` against the design found
these gaps:

| Design says | Code did |
|---|---|
| Delivery is at least once | A lost session failed every delivered command with `disconnected` |
| Never exceed `max_concurrency`; pause work as the rate limit runs low | Neither field was read: every queued command went out at once |
| Coalescing joins overlapping requests | It also joined commands already delivered, which may have read the source before the request |
| Deadlines end commands; `cancel` stops one | The hub never sent `cancel`, and the SDK ignored it; a `cancelled` reply overwrote `timed_out` |
| Freshness issues `refresh … since` | Freshness always resynced; `state` cursors were dropped |
| A resync deletes what it no longer reports | Records written by another command during the scan were deleted too |
| Connectors get helpful errors | One invalid record rejected its whole batch with a `oneOf` error and restarted the process |
| `register` carries the protocol version | It did not; and the SDK acknowledged a command only after its handler finished |

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Where do the rules live? | In `crates/seikika-connect-core`, with no I/O and an injected clock: the hub, session framing and batching, validation, reconciliation, backoff, the conformance kit and a seeded simulation. `seikika-connect` wraps it for Tokio; `seikika-connect-wasm` compiles it for the browser sandbox. One implementation, three drivers |
| What happens to delivered work when a session ends? | It is delivered again with the same id and an `attempt` number, up to three deliveries, then fails `disconnected`. A remote connector's delivery not acknowledged within 30 s is delivered again, as is its work when it registers as a new instance; a supervised process is never redelivered to while it lives, so an SDK that acknowledges late still works. A remote command past its deadline frees its slot after five seconds, even if the `cancel` goes unanswered |
| What does backpressure mean? | At most `max_concurrency` (default 1) commands are delivered and unfinished. While the declared rate limit is spent, only `interactive` work goes out. `complete` may update `rate_limit` |
| What may coalescing join? | Only a queued, undelivered command. The joined command takes the higher priority and keeps its deadline, so no requester waits longer than it asked |
| What does a deadline do? | The command becomes `timed_out`; if it was delivered, the connector gets `cancel`. A `cancelled` reply keeps `timed_out`, and one with code `deadline_exceeded` is recorded `timed_out` even when the connector noticed the deadline first; a late result can still settle it. The Rust SDK stops a handler at its deadline or on cancel, and completes a command whose deadline already passed without running it |
| What does a resync delete? | What it did not report, minus anything another command wrote while it ran, unless the deletes reach 90% of the kind or a quarantined message hid an id, including one sent under a kind the scan is not reading (then they are held) |
| What happens to an invalid message? | If it is a `record`, `delete` or `not_found` tagged with a known command, it is quarantined: dropped, reported on that command as `invalid_message`, and the command finishes `partial` at best. Anything else still rejects the batch. Every error names the field and suggests a fix |
| What else changes on the wire? | Optional `register.protocol` (`v1`; another value is refused at registration), `command.attempt`, `state.command_id`, `complete.rate_limit`, `delete.observed_at`, and `x_` extension fields on every message. All additive: existing connectors stay valid. `delete` and `not_found` ids stay unchecked strings, so a delete of an older id is still accepted |
| How do we know? | The kit gains checks for redelivery, deadlines, cancel and a malformed command line. `sim` runs four fault profiles over seeds and asserts six invariants for Seikika; CI runs it natively and in the browser engine |

## Pros and Cons of the Options

**Rejected.** Keeping the hub in `seikika-connect` and writing a JavaScript model for the docs site:
the sandbox would show a model of Seikika, not Seikika, and the two would drift. Making the Python,
Node and Go SDKs interruptible in this change: they process one command at a time and still pass,
because the kit accepts a command that finishes before its cancel arrives.

## Consequences

**Consequences.** Commands are still held in memory; durable commands remain with M5. A connector
that declared no `max_concurrency` and relied on Seikika pushing several commands at once now gets
one at a time, which is what every SDK already processed. In Rust, `seikika_connect::hub::Request` now
takes `timeout_ms` instead of a `Duration` and gains `selector` and `since`; the crate is pre-1.0 and
its callers in this repository are updated.
