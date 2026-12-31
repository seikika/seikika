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

    def test_a_rate_limit_gets_one_retry_after_a_bounded_wait(self):
        limited = ValueError(
            "HTTP 403, API rate limit exceeded. Try again after it resets"
        )
        # limit answer, what the reads do, reads made, seconds slept, error
        for limit, reads, count, slept, error in [
            ("0\n1120\n", [limited, gate.EXPECTED], 2, 125, None),
            ("40\n4000\n", [limited, gate.EXPECTED], 2, 60, None),
            ("0\n1120\n", [limited, limited], 2, 125, "rate limit"),
            ("0\n900\n", [limited, gate.EXPECTED], 2, 5, None),
            ("0\n1700\n", [limited], 1, None, "resets in 705 seconds"),
            ("", [ValueError("HTTP 404")], 1, None, "404"),
        ]:
            with (
                self.subTest(limit=limit, reads=reads),
                patch.object(gate, "read_once", side_effect=reads) as read_once,
                patch.object(gate.subprocess, "run") as run,
                patch.object(gate.time, "time", return_value=1000),
                patch.object(gate.time, "sleep") as sleep,
            ):
                run.return_value.stdout = limit
                if error:
                    with self.assertRaisesRegex(ValueError, error):
                        gate.read({}, "a" * 64)
                else:
                    self.assertEqual(gate.read({}, "a" * 64), gate.EXPECTED)
                self.assertEqual(read_once.call_count, count)
                if limit:
                    self.assertEqual(
                        run.call_args.args[0],
                        [
                            "gh",
                            "api",
                            "rate_limit",
                            "--jq",
                            ".resources.core | .remaining, .reset",
                        ],
                    )
                self.assertEqual(
                    [c.args[0] for c in sleep.call_args_list], [slept] if slept else []
                )

    def test_a_fresh_artifact_gets_a_minute_and_a_lasting_404_still_fails(self):
        missing = ValueError(
            "unexpected dataset read failure: error: GitHub refused the artifact download: HTTP 404."
        )
        waits = list(gate.ARTIFACT_WAITS)
        for kind, reads, slept, error in [
            ("github", [missing, gate.EXPECTED], waits[:1], None),
            ("github", [missing, None], waits[:1], None),
            ("github", [missing] * (len(waits) + 1), waits, "HTTP 404"),
            ("github", [ValueError("HTTP 401")], [], "HTTP 401"),
            ("directory", [missing], [], "HTTP 404"),
        ]:
            with (
                self.subTest(kind=kind, reads=reads),
                patch.object(gate, "read_once", side_effect=reads) as read_once,
                patch.object(gate.time, "sleep") as sleep,
            ):
                if error:
                    with self.assertRaisesRegex(ValueError, error):
                        gate.read({"kind": kind}, "a" * 64)
                else:
                    self.assertEqual(gate.read({"kind": kind}, "a" * 64), reads[-1])
                self.assertEqual([c.args[0] for c in sleep.call_args_list], slept)
                self.assertEqual(read_once.call_count, len(reads))

    def test_a_failed_limit_lookup_keeps_the_download_error(self):
        with (
            patch.object(
                gate, "read_once", side_effect=ValueError("API rate limit exceeded")
            ),
            patch.object(
                gate.subprocess,
                "run",
                side_effect=gate.subprocess.CalledProcessError(1, "gh"),
            ),
            self.assertRaisesRegex(ValueError, "API rate limit exceeded"),
        ):
            gate.read({}, "a" * 64)


if __name__ == "__main__":
    unittest.main()
