"""Controls for the release and GitHub Actions data rehearsal."""

import hashlib
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import yaml

import data_release as gate


class ReleaseTest(unittest.TestCase):
    def test_all_four_self_portal_consumers_use_the_one_capture(self):
        jobs = yaml.safe_load((gate.ROOT / ".github/workflows/ci.yml").read_text())[
            "jobs"
        ]
        steps = jobs["rust-self-portal"]["steps"]
        producers = [s for s in steps if "mise run evidence:self " in s.get("run", "")]
        self.assertEqual(len(producers), 1)
        self.assertEqual(producers[0]["id"], "coverage")
        for command in (
            "rehearse:cloudflare-stage",
            "check:federation-parity",
            "seikika:assess",
            "./actions/report",
        ):
            matches = [s for s in steps if command in s.get("run", s.get("uses", ""))]
            with self.subTest(command=command):
                self.assertEqual(len(matches), 1)
                step = matches[0]
                self.assertLess(steps.index(producers[0]), steps.index(step))
                self.assertEqual(
                    step["env"]["SEIKIKA_INTERNAL_SELF_PLAN"],
                    "${{ runner.temp }}/self-evidence/plan.json",
                )
                self.assertEqual(
                    step["env"]["SEIKIKA_INTERNAL_SELF_SHA256"],
                    "${{ steps.coverage.outputs.sha256 }}",
                )

    def test_real_cold_cache(self):
        with tempfile.TemporaryDirectory() as directory:
            inventory = Path(directory) / "payments"
            gate.rehearse(
                {"kind": "directory", "path": str(inventory)}, gate.produce(inventory)
            )

    def test_only_pinned_archives_reach_the_extractor(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / "release"
            archive.write_bytes(b"original")
            digest = hashlib.sha256(archive.read_bytes()).hexdigest()
            gate.verify(archive, digest)
            archive.write_bytes(b"replacement")
            with self.assertRaisesRegex(ValueError, "checksum"):
                gate.verify(archive, digest)

    def test_artifact_needs_both_decisions_and_a_refusal(self):
        with patch.object(gate, "read") as read:
            read.side_effect = [gate.EXPECTED, None]
            gate.rehearse({"kind": "directory"}, "a" * 64)
            self.assertEqual(read.call_count, 2)
            self.assertNotEqual(
                read.call_args_list[0].args[1], read.call_args_list[1].args[1]
            )
            for results in [[{}, None], [gate.EXPECTED, gate.EXPECTED]]:
                read.side_effect = results
                with self.assertRaises(ValueError):
                    gate.rehearse({}, "a" * 64)


if __name__ == "__main__":
    unittest.main()
