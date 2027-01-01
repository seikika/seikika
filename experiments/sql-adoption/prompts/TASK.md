# Require a review and a successful build before release

Every item in inventory (one file path per ID in the full run) needs two decisions, `review` and `build`.
The input files inventory.json and observations.json each contain a
`rows` array of objects. Inventory rows have a unique nonempty text
`id`. Observations have an inventory `id` and integer or null `review`
and `build` fields. These fields are independent. A 1 passes, a 0 fails
and a missing row or null means unknown.

Output JSON with a `rows` array. Every item needs a text `subject`
equal to the id, a `rule` and an `outcome` of pass, fail or unknown.
Extra properties and row order are immaterial. Exit 0 only for complete
success across a nonempty inventory. Exit 1 for failures, unknowns or
an empty inventory. Refuse duplicate keys, malformed decisions and
input marked `incomplete: true` with exit 2 and no stdout. Never contact
a service. Preserve a capture and repeat exactly after both inputs
are removed.

- In the SQL arm submit checks.yaml for `seikika sql --checks`.
  The harness supplies `byo.inventory` and `byo.observations` with the
  above types, runs the capture and invokes replay.
- In the Node arm submit one check.mjs using Node 24 builtins.
  Read the two files from the current directory. The harness invokes
  `node check.mjs --capture run.json` then `node check.mjs --replay run.json`.
  Save the observations and inventory in run.json.

Try inventory `{"rows":[{"id":"a"},{"id":"b"}]}` and observations
`{"rows":[{"id":"b","review":1,"build":0}]}`. Expect exit 1 with two
unknowns for a and one pass and one failure for b.
