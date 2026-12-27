---
date: 2026-12-26
---

# Eighteen public catalogs against a real Backstage

**A portal now answers 4,421 of 4,505 catalog requests as the Backstage it was imported from. Before this work it
was 3,126.** We loaded 18 public catalogs into Backstage 1.58.0 and into Seikika at 762276a7, sent both the same
requests, and changed the connector, the package, the surface and the guide until what remained had a reason.
[Method, table of reasons and limits](../../experiments/backstage-answer-key/README.md)

## What the comparison found

| Fault | Fix |
|---|---|
| Entities outside the `default` namespace, and all people, had another reference in the compatible API | `deployment` on the surface keeps the original |
| Annotations, links, labels, custom metadata and extra `spec` fields were lost or in another place | The package keeps them and the surface serves them in place |
| API definitions read `unknown` | Read from the portal's document endpoint |
| `subdomainOf`, and what an API depends on, were not imported | Imported |
| A relation to a missing owner was gone | It stays, as in Backstage |

## What eight fresh readers found that the comparison could not

- A script that compares `spec.owner` in the answer with a short name found nothing. The comparison sent filters and
  never looked at how an answer is spelled. Three of three readers named this as the reason not to switch.
- The guide told people to give each client a `--scope read` token. The surface refused that token. Our own
  comparison used the development header, so it could not see this.
- A client that names no limit got 20 entities where Backstage gives 200. Every request of the comparison named one.
  It now has one that does not.
- With Postgres, every changed manifest makes the portal refuse requests until the operator approves it. The guide
  did not say so.

**Lesson:** an answer key tests the questions that its author thought of. A reader with a task asks others.

## Checked

`cargo test` for the API, authorization, surface, connector, model and derivation crates, Clippy on the workspace,
and `scripts/backstage-acceptance.sh` with Backstage's client passed during this work. The [decision](../decisions/D01MAT57XNBKS0HSB3F6JGJ3JEK.md)
says what the surface promises from now on.

## Not checked

- No reader had tried the final build when this was written. Two did the next day:
  [their decisions](../../experiments/backstage-answer-key/README.md#ten-readers).
- The entities that a portal lists are larger. We did not time lists.
