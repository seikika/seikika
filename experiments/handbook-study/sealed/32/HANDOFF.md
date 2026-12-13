# Month 0 recovery

A listed backup can restore yesterday’s file under the right name. Pass only when a fresh restore succeeds and the readback SHA-256 matches the independently retained original. A failed restore blocks release even if the hashes are missing. Compare hashes only after confirmed success. Missing or malformed evidence otherwise leaves recovery unknown.

The sample passed. No live restore was supplied, and matching bytes leave usability untested. The export service maintainer should repeat the restore with the customer format after a storage change and escalate if matching bytes still cannot be opened.
