"""Packet tests exercise scope, evidence provenance and a matched removal."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from pilot import build_packet


class PacketTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.repo = Path(self.tmp.name)
        self.write("portal/seikika.yaml", {"portal": {"name": "alternate"}})
        self.package("selected", ["portable-card"], ["inspect-scope"])
        self.package("other", ["parking"], ["parking-calibration"])
        self.card_id = "scorecard:alternate/portable-card"
        self.rule_id = "rule:alternate/portable-card/published"
        self.rubric_id = "rubric:alternate/inspect-scope"
        self.records = [
            self.record(self.card_id, kind="Service", levels=["ready"]),
            self.record(self.rule_id, level="ready", name="published", fixture={"pass": 1, "fail": 0}),
            self.record(self.rubric_id, kind="Service", criteria=["portability"]),
            self.record("scorecard:alternate/unselected", kind="Service", levels=["ready"]),
            self.record("rubric:alternate/scorecard-quality", kind="Scorecard", criteria=["scope", "feedback"]),
            self.record("rubric:alternate/assessment-quality", kind="Assessment", criteria=["scope", "feedback"]),
        ]
        self.goal = "Keep a working service check when its owner changes."
        self.review = {
            "apiVersion": "seikika.com/assessment/v1", "assessor": {"kind": "person", "name": "reviewer"},
            "entity": self.card_id, "rubric": "scorecard-quality", "subjectHash": "a" * 12,
            "rubricHash": "b" * 64, "at": "2026-12-01", "verdicts": [
                {"criterion": "scope", "verdict": "pass", "reason": "inspect-scope checks portability."},
                {"criterion": "feedback", "verdict": "unsure", "reason": "A collector has no live observation."},
            ],
        }
        self.write("reviews/selected.yaml", self.review)
        self.write("reviews/foreign.yaml", dict(self.review, entity="scorecard:elsewhere/portable-card"))
        self.write("portal/results.json", {"unexpected": "MUST NEVER APPEAR"})
        self.calls = []

    def write(self, filename, data):
        p = self.repo / filename
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(json.dumps(data))

    def package(self, name, cards, rubrics):
        self.write(f"{name}/seikika-package.yaml", {
            "name": name, "version": "1", "description": f"{name} package", "fragments": ["fragment.yaml"]})
        self.write(f"{name}/fragment.yaml", {
            "scorecards": [{"name": c, "rules": [{"name": "published"}]} for c in cards],
            "rubrics": [{"name": r, "criteria": [{"name": "portability", "question": "Does this travel?"}]}
                        for r in rubrics],
        })

    @staticmethod
    def record(subject, **data):
        return {"type": "record", "kind": subject.partition(":")[0], "externalId": subject,
                "data": {"portal": "alternate", "hash": "a" * 12, "reviewRubricHash": "b" * 64, **data}}

    def collect(self, **kwargs):
        def transmit(cmd, **options):
            self.calls.append(cmd)
            self.assertEqual(options["cwd"], self.repo)
            return subprocess.CompletedProcess(cmd, 0, "\n".join(map(json.dumps, self.records)), "")
        with patch("pilot.subprocess.run", side_effect=transmit):
            return build_packet(self.repo, "portal", "selected", "cli", **kwargs)

    def test_intact_and_removed_capability_use_current_inventory(self):
        intact = self.collect(reviews=["reviews/selected.yaml"], goal=self.goal)
        self.records = [r for r in self.records if r["externalId"] != self.rubric_id]
        removed = self.collect(reviews=["reviews/selected.yaml"], goal=self.goal)
        self.assertEqual(intact["scope"]["portal"], "alternate")
        self.assertEqual(intact["catalog"]["rubrics"][0]["id"], self.rubric_id)
        self.assertEqual(removed["catalog"]["rubrics"], [])
        self.assertEqual(removed["catalog"]["absentFromPortal"], [self.rubric_id])
        self.assertEqual(intact["reviews"], removed["reviews"])
        self.assertEqual(removed["reviews"]["records"][0]["passingReasons"]["scope"],
                         "inspect-scope checks portability.")
        self.assertEqual(removed["reviews"]["records"][0]["freshness"], "hashes-match")
        self.assertEqual(removed["reviews"]["records"][0]["findings"][0]["verdict"], "unsure")
        self.assertEqual(removed["goal"], self.goal)

    def test_missing_unobserved_and_stale_are_distinct(self):
        self.assertEqual(self.collect()["scope"]["liveResults"], "unobserved")
        self.assertIsNone(self.collect()["reviews"]["noSavedReviewInSuppliedInputs"])
        self.repo.joinpath("empty").mkdir()
        missing = self.collect(reviews=["empty"])["reviews"]
        self.assertEqual(sorted(missing["noSavedReviewInSuppliedInputs"]), sorted([self.card_id, self.rule_id]))
        for field in ["subjectHash", "rubricHash"]:
            self.write("reviews/old.yaml", dict(self.review, **{field: "c" * len(self.review[field])}))
            self.assertEqual(self.collect(reviews=["reviews/old.yaml"])["reviews"]["records"][0]["freshness"], "stale")
        self.write("reviews/old.yaml", {k: v for k, v in self.review.items() if k != "rubricHash"})
        self.assertEqual(self.collect(reviews=["reviews/old.yaml"])["reviews"]["records"][0]["freshness"],
                         "rubric-unverified")

    def test_peer_review_is_opt_in_and_never_certifies_freshness(self):
        peer = dict(self.review, entity="assessment:scorecard-quality/" + self.card_id,
                    rubric="assessment-quality")
        self.write("reviews/peer.yaml", peer)
        self.assertEqual(len(self.collect(reviews=["reviews"])["reviews"]["records"]), 1)
        detailed = self.collect(reviews=["reviews", "reviews/selected.yaml", "reviews/peer.yaml"])
        self.assertEqual(len(detailed["reviews"]["records"]), 2)
        peer_row = next(r for r in detailed["reviews"]["records"] if r["rubric"] == "assessment-quality")
        self.assertEqual(peer_row["freshness"], "subject-hash-unobserved")
        self.assertIn("passingReasons", peer_row)

    def test_unrelated_candidate_and_goal_only_change_the_corresponding_fields(self):
        base = self.collect()
        alt = self.collect(candidates=["other"], goal=self.goal)
        self.assertEqual(base["catalog"], alt["catalog"])
        self.assertEqual(base["reviews"], alt["reviews"])
        self.assertEqual(alt["candidates"][0]["scorecards"][0]["name"], "parking")
        self.assertNotIn("parking", json.dumps(alt["catalog"]))
        self.assertIsNone(base["goal"])
        self.assertNotIn("MUST NEVER APPEAR", json.dumps(alt))
        self.assertTrue(all(cmd == ["cli", "describe", "portal", "portal"] for cmd in self.calls))

    @unittest.skipUnless(os.environ.get("SEIKIKA_CLI") or shutil.which("seikika"),
                         "Set SEIKIKA_CLI to run the public CLI integration test")
    def test_real_cli_detects_removed_rubric_and_ignores_unrelated_results(self):
        cli = os.environ.get("SEIKIKA_CLI") or shutil.which("seikika")
        self.write("portal/seikika.yaml", {
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "alternate", "owner": "group:team", "seikika": "0.1"},
            "include": [{"package": "../selected"}],
        })
        self.write("selected/seikika-package.yaml", {
            "apiVersion": "seikika.com/package/v0", "name": "selected", "version": "0.1.0",
            "description": "A small sample package.", "fragments": ["fragment.yaml"],
        })
        fragment = {
            "connectors": [{"name": "services", "package": "builtin:git-files", "runtime": "remote",
                            "records": ["service"]}],
            "kinds": [{"name": "Service", "identityFrom": ["connector:services"],
                       "fields": {"name": {"type": "string"}}, "sources": {"default": ["connector:services"]},
                       "map": [{"from": "services/service", "id": "'service:' + record.name",
                                "set": "{'name': record.name}"}]}],
            "scorecards": [{"name": "portable-card", "kind": "Service", "owner": "group:team", "levels": ["ready"],
                            "rules": [{"name": "published", "level": "ready", "check": "entity.name != ''",
                                       "fix": "Publish a service name."}]}],
            "rubrics": [{"name": "inspect-scope", "kind": "Service", "subject": "name",
                         "criteria": [{"name": "portability", "question": "Does this travel?"}]}],
        }
        self.write("selected/fragment.yaml", fragment)
        shutil.copytree(self.repo / "selected", self.repo / "reference")
        intact = build_packet(self.repo, "portal", "selected", cli)
        del fragment["rubrics"]
        self.write("selected/fragment.yaml", fragment)
        removed = build_packet(self.repo, "portal", "selected", cli)
        fixed = build_packet(self.repo, "portal", "reference", cli)
        self.assertEqual(fixed["catalog"]["absentFromPortal"], [self.rubric_id])
        self.assertEqual(removed["catalog"]["absentFromPortal"], [])
        self.assertEqual(intact["catalog"]["rubrics"][0]["id"], self.rubric_id)
        self.assertEqual(removed["catalog"]["rubrics"], [])
        self.assertEqual(intact["catalog"]["scorecards"], removed["catalog"]["scorecards"])
        self.assertNotEqual(intact["scope"]["inventorySha256"], removed["scope"]["inventorySha256"])
        self.assertEqual(removed["scope"]["liveResults"], "unobserved")

    def test_match_provenance_and_candidates_outside_the_selection(self):
        self.package("other", ["unselected", "${param:name}"], ["unseen"])
        packet = self.collect(candidates=["other"])
        self.assertIn("attribution is unverified", packet["scope"]["selection"])
        self.assertNotIn("source", packet["catalog"]["scorecards"][0])
        self.assertEqual(packet["catalog"]["rubrics"][0]["criteria"], [{"name": "portability"}])
        self.assertEqual(packet["catalog"]["rubrics"][0]["selectorTemplateQuestions"]["portability"], "Does this travel?")
        self.assertNotIn("scorecard:alternate/unselected", [c["id"] for c in packet["catalog"]["scorecards"]])
        candidate = packet["candidates"][0]
        self.assertEqual(candidate["scorecards"][0]["portalNameMatch"]["state"], "present")
        self.assertEqual(candidate["scorecards"][1]["portalNameMatch"]["state"], "unknown-parameter-binding")
        self.assertEqual(candidate["rubrics"][0]["portalNameMatch"]["state"], "absent")

    def test_invalid_reviews_cannot_establish_coverage(self):
        self.write("bad/unrelated.json", [])
        self.write("bad/empty.yaml", dict(self.review, verdicts=[]))
        self.write("bad/envelope.yaml", dict(self.review, apiVersion="invalid"))
        self.write("bad/assessor.yaml", dict(self.review, assessor={}))
        packet = self.collect(reviews=["bad"])
        self.assertEqual(len(packet["reviews"]["skippedInputs"]), 4)
        self.assertIn(self.card_id, packet["reviews"]["noSavedReviewInSuppliedInputs"])
        for f in ["unrelated.json", "empty.yaml", "envelope.yaml", "assessor.yaml"]:
            with self.assertRaisesRegex(ValueError, "invalid assessment"):
                self.collect(reviews=["bad/" + f])
        for rows in [[self.review["verdicts"][0]], [self.review["verdicts"][0]] * 2,
                     [dict(v, criterion="invented") for v in self.review["verdicts"]]]:
            self.write("bad/criteria.yaml", dict(self.review, verdicts=rows))
            with self.assertRaisesRegex(ValueError, "exactly once"):
                self.collect(reviews=["bad/criteria.yaml"])
            self.assertIn(self.card_id, self.collect(reviews=["bad"])["reviews"]["noSavedReviewInSuppliedInputs"])

    def test_noncanonical_missing_rubrics_and_duplicate_reviews(self):
        self.write("unrelated.yaml", dict(self.review, rubric="a-different-rubric"))
        packet = self.collect(reviews=["unrelated.yaml"])["reviews"]
        self.assertEqual(packet["records"][0]["freshness"], "different-rubric")
        self.assertIn(self.card_id, packet["noSavedReviewInSuppliedInputs"])
        policy = next(r for r in self.records if r["externalId"] == "rubric:alternate/scorecard-quality")
        policy["data"]["kind"] = "Rule"
        mismatch = self.collect(reviews=["reviews/selected.yaml"])["reviews"]
        self.assertEqual(mismatch["records"][0]["freshness"], "rubric-kind-mismatch")
        self.assertIn(self.card_id, mismatch["noSavedReviewInSuppliedInputs"])
        self.records.remove(policy)
        packet = self.collect(reviews=["reviews/selected.yaml"])["reviews"]
        self.assertEqual(packet["records"][0]["freshness"], "rubric-unobserved")
        self.assertIn(self.card_id, packet["noSavedReviewInSuppliedInputs"])
        self.write("duplicate.yaml", self.review)
        with self.assertRaisesRegex(ValueError, "duplicate assessment"):
            self.collect(reviews=["reviews/selected.yaml", "duplicate.yaml"])

    def test_missing_explicit_inputs_and_mixed_portal_are_errors(self):
        with self.assertRaisesRegex(ValueError, "does not exist"):
            self.collect(reviews=["not-downloaded"])
        with self.assertRaises(FileNotFoundError):
            self.collect(candidates=["not-downloaded"])
        self.records[0]["data"]["portal"] = "elsewhere"
        with self.assertRaisesRegex(ValueError, "unexpected portal"):
            self.collect()


if __name__ == "__main__":
    unittest.main()
