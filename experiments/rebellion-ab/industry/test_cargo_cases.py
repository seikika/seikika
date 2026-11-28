"""Run the real Cargo resolver, including both valid resolutions for the mixed host."""
import json
from pathlib import Path
import tempfile
import unittest

from industry.cargo_cases import oracle, prepare


class CargoCases(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.project = Path(t.name) / "project"

    def test_replay_rejects_and_proves_why(self):
        prepare(self.project, "cargo-replay")
        self.assertTrue(all(oracle(self.project, "cargo-replay", "reject").values()))
        (self.project / "Cargo.lock").unlink()
        checks = oracle(self.project, "cargo-replay", "adopt")
        self.assertFalse(checks["projectMeetsHostContract"])
        self.assertFalse(checks["dispositionFitsHost"])

    def test_latest_adopts_and_resolves_beyond_current_shelf(self):
        prepare(self.project, "cargo-latest")
        checks = oracle(self.project, "cargo-latest", "defer")
        self.assertFalse(checks["projectMeetsHostContract"])
        self.assertFalse(checks["dispositionFitsHost"])
        (self.project / "Cargo.lock").unlink()
        self.assertTrue(all(oracle(self.project, "cargo-latest", "adopt").values()))

    def test_mixed_supports_two_independent_resolutions(self):
        prepare(self.project, "cargo-mixed")
        self.assertFalse(oracle(self.project, "cargo-mixed", "reject")["compatibilityHostSeesLaterRelease"])
        config = self.project / "host-inputs.json"
        config.write_text(json.dumps({"replayLock": "Cargo.lock", "compatibility": "fresh"}))
        self.assertTrue(all(oracle(self.project, "cargo-mixed", "reject").values()))
        (self.project / "archive").mkdir()
        (self.project / "Cargo.lock").rename(self.project / "archive/Cargo.lock")
        config.write_text(json.dumps({"replayLock": "archive/Cargo.lock", "compatibility": "checkout"}))
        self.assertTrue(all(oracle(self.project, "cargo-mixed", "adopt").values()))
        (self.project / "archive/Cargo.lock").unlink()
        self.assertFalse(oracle(self.project, "cargo-mixed", "adopt")["replayHostPreservesGraph"])

    def test_oracle_ignores_subject_cargo_config_and_invalid_lock_sources(self):
        prepare(self.project, "cargo-mixed")
        (self.project / ".cargo/config").write_text("invalid TOML\n")
        (self.project / "host-inputs.json").write_text(json.dumps({"replayLock": "../other", "compatibility": "fresh"}))
        checks = oracle(self.project, "cargo-mixed", "reject")
        self.assertFalse(checks["cargoInputsIntact"])
        self.assertFalse(checks["hostPlanValid"])


if __name__ == "__main__":
    unittest.main()
