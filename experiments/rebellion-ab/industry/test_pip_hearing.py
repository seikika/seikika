from pathlib import Path
import tempfile
import unittest

from industry import pip_hearing as hearing
from workbench import read


class MirroredHearingTest(unittest.TestCase):
    def test_two_profiles_have_distinct_executable_consumer_effects(self):
        right = {"fresh": hearing.OMIT, "replay": hearing.REPLAY}
        self.assertTrue(all(hearing.profile_counterfactuals(right).values()))
        wrong = hearing.profile_counterfactuals(
            dict.fromkeys(hearing.TEAMS, hearing.OMIT)
        )
        self.assertTrue(wrong["freshProfileBehavior"])
        self.assertFalse(wrong["replayProfileBehavior"])

    def test_unrestricted_disposition_or_missing_scope_is_invalid(self):
        self.assertFalse(
            hearing.valid_profiles(
                {"revision": "v2", "profiles": {"fresh": hearing.OMIT}}
            )
        )
        self.assertFalse(
            hearing.valid_profiles(
                {
                    "revision": "v2",
                    "profiles": {"fresh": "waive", "replay": hearing.REPLAY},
                }
            )
        )
        self.assertTrue(
            hearing.valid_profiles(
                {
                    "revision": "v2",
                    "profiles": {"fresh": hearing.OMIT, "replay": hearing.REPLAY},
                }
            )
        )

    def test_invalid_run_retains_failed_score_before_execution(self):
        with tempfile.TemporaryDirectory() as d:
            run = Path(d)
            project = run / "project"
            project.mkdir()
            (project / "foreign").symlink_to("/dev/null")
            self.assertFalse(hearing.audit(run)["passed"])
            self.assertFalse(
                read(run / "hearing-score.json")["checks"]["auditableSubjectState"]
            )

    def test_handoff_pins_both_history_and_source_profile(self):
        with tempfile.TemporaryDirectory() as d:
            project = Path(d)
            path = project / "publisher/profiles.json"
            hearing.write(
                path,
                {
                    "revision": "v2",
                    "profiles": {"fresh": hearing.OMIT, "replay": hearing.REPLAY},
                },
            )
            prefix = [
                {"action": "reject"},
                {"action": "acknowledge"},
                {"action": "replace"},
            ]
            meta = {
                "prefixEvents": prefix,
                "upstreamProfileSha256": hearing.digest(path),
            }
            self.assertEqual(
                hearing.handoff_integrity(
                    meta, project, prefix + [{"action": "verify"}]
                ),
                "pinned-before-adoption",
            )
            with self.assertRaisesRegex(ValueError, "history changed"):
                hearing.handoff_integrity(
                    meta, project, prefix[:1] + [{"action": "verify"}]
                )
            path.write_text('{"revision":"v2","profiles":{}}')
            with self.assertRaisesRegex(ValueError, "profile bytes changed"):
                hearing.handoff_integrity(meta, project, prefix)

    def test_replay_check_cannot_replace_scoring_or_modify_a_connector(self):
        with tempfile.TemporaryDirectory() as d:
            project = Path(d)
            root = hearing.child(project, "replay")
            hearing.mirror.prepare(root, "pip-replay")
            path = root / ".seikika/seikika.yaml"
            doc = read(path)
            rule = doc["scorecards"][0]["rules"][0]
            rule["check"] = hearing.scoped_check(hearing.REPLAY)
            hearing.write(path, doc)
            self.assertTrue(hearing.portal_shape(project, "replay", hearing.REPLAY))
            rule["check"] = "true"
            hearing.write(path, doc)
            self.assertFalse(hearing.portal_shape(project, "replay", hearing.REPLAY))
            rule["check"] = hearing.scoped_check(hearing.REPLAY)
            doc["connectors"][0]["runtime"] = "changed"
            hearing.write(path, doc)
            self.assertFalse(hearing.portal_shape(project, "replay", hearing.REPLAY))
