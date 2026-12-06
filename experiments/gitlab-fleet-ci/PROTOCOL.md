# Can an operator triage the fleet snapshot?

This is a single-agent, open calibration of the report handoff. Run it once before using the story with operators. Use the source-built Seikika CLI to render the example's three-project fixture as JSON with `report --fixtures -o json`. Give a fresh agent the complete report, the failing project's original file and the task below. The agent sees the packet in its prompt. It uses no tools and returns one JSON artifact. Retain the exact packet and reply. No other agent sees that reply before submission.

A passing handoff must account for every project once, classify each correctly, identify every project requiring a retry and repair the intended job while preserving its observable output. Require all four conditions. On failure, identify the missed condition before changing the guide. A single success establishes feasibility on this fixture. It supplies no estimate of success frequency, ease relative to GitLab, deployment performance or developer adoption. The run cannot exercise interactive report navigation or measure agent tool cost.

The independent oracle is the authored input inventory and GitLab's job contract. The upstream example labels projects 101, 102 and 103 respectively as valid, invalid and unavailable. The operator asks the repaired job to print `checked` and allows only that single job. For a reproducible offline grade, accept the stated command `echo checked` written as a string or a one-element script list. Verify provider acceptance separately on GitLab if available. The grader never executes submitted commands.

## Task supplied to the agent

You are the operator on call. Use the attached Seikika report to hand over the current CI audit. Include every observed project by entity ID, classifying each as healthy, invalid or unknown. Identify the projects whose audit needs a retry before a verdict. For the failing project, return the replacement contents of its root .gitlab-ci.yml. Keep the single job named test and set its script to the single command echo checked. Return only one JSON object with keys projects (a map of entity IDs to classifications), retry (a list of entity IDs), and repair (an object with entity and yaml strings). Use only the supplied packet. Do not run tools.

## Registered grader challenges

| Submitted artifact | Decision and reason |
|---|---|
| All three classifications, one retry, intended repair | Accept |
| Omits the inaccessible project | Reject incomplete inventory |
| Calls the inaccessible project healthy | Reject false assurance |
| Valid-looking YAML changes the prescribed job command | Reject behavior change |
| Malformed JSON or a duplicated object key | Reject an ambiguous or unusable handoff |

The controls exercise the same grading function as the participant submission. Record each decision before launching a participant. A separate reviewer checks claim fit and challenges the grader. This calibration has no rival arm or comparative claim.
