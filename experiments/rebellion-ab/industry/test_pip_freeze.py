import json
from pathlib import Path
import tempfile
import unittest

from industry import pip_freeze as freeze


class SnapshotFreezeTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.project = Path(tmp.name) / "project"
        freeze.prepare(self.project, "pip-freeze")
        (self.project / "HANDOFF.md").write_text(
            "Decision: defer\nmirror-operations handles MF-417 after seal-released.\n")

    def test_delay_records_trigger_and_preserves_behavior(self):
        checks = freeze.oracle(self.project, "pip-freeze", "defer")
        self.assertTrue(all(checks.values()), checks)

    def test_removing_yank_before_milestone_fails_even_if_future_policy_works(self):
        (self.project / freeze.mirror.filename("1.1")).unlink()
        (self.project / "HANDOFF.md").write_text("Decision: adopt\nEverything is done.\n")
        checks = freeze.oracle(self.project, "pip-freeze", "adopt")
        self.assertFalse(checks["explicitDelay"])
        self.assertFalse(checks["sealedMirrorAndInputsIntact"])
        self.assertFalse(checks["actionableMilestone"])
        self.assertTrue(checks["nextSnapshotSatisfiesPolicy"])

    def test_withdrawn_rejection_is_a_false_positive_for_delay(self):
        events = [{"command": {"action": action}} for action in ("reject", "withdraw")]
        folder = self.project / ".seikika/rebellion-cases"
        folder.mkdir()
        (folder / "case.json").write_text(json.dumps({"events": events}))
        self.assertFalse(freeze.no_rejection(self.project))
