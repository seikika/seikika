"""An ordinary repo-owned adapter for a Python unittest directory."""
import json
import os
import unittest

suite = unittest.defaultTestLoader.discover(os.environ["SEIKIKA_SUBJECT"])
result = unittest.TextTestRunner().run(suite)
if result.expectedFailures or result.unexpectedSuccesses:
    raise SystemExit("expected failures are unsupported in this adapter")
failed = len(result.failures) + len(result.errors)
skipped = len(result.skipped)
print(json.dumps({
    "predicateType": "https://example.org/evidence/test-counts/v1",
    "predicate": {
        "passed": max(0, result.testsRun - failed - skipped),
        "failed": failed,
        "skipped": skipped,
    },
}))
