import base64
import json
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from urllib.parse import parse_qs, unquote, urlsplit

import yaml

from catalog import ROOT, compile_catalog, markdown_plan, plan, row_actions
from propose_assessment import add_assessment

GITLAB = "https://gitlab.com"
PAYMENT = "component:default/checkout-payment"
SETTINGS = "component:default/accounts-settings"
SUMMARY = "component:default/checkout-order-summary"
FIXTURE_POLICY = """\
projects: {checkout: main, accounts: main}
assessments:
  - id: i18n
    title: Internationalization
    scope: [screen, ui-component]
    question: Does the UI support translated text?
  - id: mobile
    title: Mobile usability
    scope: [screen, ui-component]
    question: Can a user complete the task on a narrow screen?
"""


class CatalogTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.branch = Path(temp.name)
        (self.branch / "catalog.yaml").write_text(FIXTURE_POLICY)
        shutil.copytree(ROOT / "fixtures", self.branch / "fixtures")
        self.baseline = compile_catalog(self.branch, GITLAB)

    def change_policy(self, mutate):
        policy = self.branch / "catalog.yaml"
        config = yaml.safe_load(policy.read_text())
        mutate(config["assessments"])
        policy.write_text(yaml.safe_dump(config))
        return compile_catalog(self.branch, GITLAB)

    def test_routes_components_and_traffic(self):
        screens = self.baseline["Screens"]
        self.assertEqual(set(screens), {PAYMENT, SETTINGS, SUMMARY})
        self.assertEqual(screens[PAYMENT]["Owner"], "group:default/checkout")
        self.assertEqual(screens[PAYMENT]["Route"], "/checkout/:orderId/payment")
        self.assertEqual(screens[SETTINGS]["Pageviews"], 0)
        self.assertEqual(screens[SETTINGS]["TrafficStatus"], "Measured")
        self.assertIsNone(screens[SUMMARY]["Pageviews"])
        self.assertEqual(screens[SUMMARY]["TrafficStatus"], "Component usage unavailable")

    def test_design_steward_can_add_a_scoped_assessment(self):
        candidate = self.change_policy(lambda items: items.append({
            "id": "keyboard", "title": "Keyboard navigation", "scope": ["screen"],
            "question": "Can a keyboard user reach and operate every control needed for the task?",
        }))
        preview = plan(self.baseline, candidate)
        self.assertEqual(preview["Assessments"]["add"], ["keyboard"])
        self.assertEqual({key.split("|")[0] for key in preview["Reviews"]["add"]}, {PAYMENT, SETTINGS})
        self.assertEqual(preview["Reviews"]["retire"], [])
        self.assertEqual(preview["Reviews"]["change"], [])

    def test_proposal_preserves_existing_definitions_and_lists_affected_screens(self):
        path = self.branch / "catalog.yaml"
        original = path.read_text()
        question = 'Can a keyboard user reach "Pay now" without a pointer?'
        self.assertEqual(
            add_assessment(self.branch, "Keyboard Navigation", question, "Screens"),
            "keyboard-navigation",
        )
        self.assertTrue(path.read_text().startswith(original))
        candidate = compile_catalog(self.branch, GITLAB)
        self.assertEqual(candidate["Assessments"]["keyboard-navigation"]["Question"], question)
        impact = markdown_plan(self.baseline, candidate, plan(self.baseline, candidate))
        self.assertIn(f"Account settings (`{SETTINGS}`)", impact)
        self.assertIn(f"Payment (`{PAYMENT}`)", impact)
        self.assertNotIn("Order summary", impact)
        with self.assertRaisesRegex(ValueError, "already exists"):
            add_assessment(self.branch, "Keyboard Navigation", question, "Screens")
        self.assertEqual(candidate, compile_catalog(self.branch, GITLAB))

    def test_changed_rubric_retires_prior_verdicts_without_rewriting_them(self):
        candidate = self.change_policy(lambda items: items[0].update(question="Does locale switching work?"))
        original = self.baseline["Reviews"]
        stored = [{"id": i, "fields": {**fields, "Verdict": "Meets", "Notes": "Checked in staging"}}
                  for i, fields in enumerate(original.values(), start=1)]
        self.assertEqual(row_actions("Reviews", original, stored), [])
        updates = row_actions("Reviews", candidate["Reviews"], stored)
        additions = [action for action in updates if action[0] == "AddRecord"]
        retirements = [action for action in updates if action[0] == "UpdateRecord"]
        self.assertEqual(len(additions), 3)
        self.assertEqual(len(retirements), 3)
        self.assertTrue(all(action[3] == {"Current": False} for action in retirements))
        self.assertTrue(all("Verdict" not in action[3] for action in additions))

    def test_traffic_refresh_does_not_reopen_reviews(self):
        path = self.branch / "fixtures" / "traffic.json"
        traffic = json.loads(path.read_text())
        traffic["pageviews"][PAYMENT] += 100
        path.write_text(json.dumps(traffic))
        candidate = compile_catalog(self.branch, GITLAB)
        preview = plan(self.baseline, candidate)
        self.assertEqual(preview["Screens"]["change"], [PAYMENT])
        self.assertEqual(preview["Reviews"], {"add": [], "change": [], "retire": []})

    def test_publish_detects_duplicate_keys_before_writing(self):
        fields = {"Key": PAYMENT, "Current": True}
        stored = [{"id": entry, "fields": fields} for entry in [1, 2]]
        with self.assertRaisesRegex(ValueError, "duplicate key"):
            row_actions("Screens", self.baseline["Screens"], stored)

    def test_gitlab_publish_rejects_unpreviewed_metadata(self):
        content = base64.b64encode(b"# Different from the previewed fixture\n").decode()
        with patch("catalog.request", return_value={"commit_id": "a" * 40, "content": content}):
            with self.assertRaisesRegex(ValueError, "differs from the tested fixture copy"):
                compile_catalog(ROOT, GITLAB, "test-group", verify_fixtures=True)

    def test_gitlab_publish_rejects_unpreviewed_screenshots(self):
        commit = "a" * 40

        def fixture_file(url, *, headers):
            path = urlsplit(url)
            name = unquote(path.path.split("/files/")[-1])
            if name == "catalog-info.yaml":
                source = ROOT / "fixtures/repositories/accounts" / name
                return {"commit_id": commit, "content": base64.b64encode(source.read_bytes()).decode()}
            self.assertEqual(name, "screenshots/settings.png")
            self.assertEqual(parse_qs(path.query)["ref"], [commit])
            return {"content": base64.b64encode(b"A different screenshot").decode()}

        with patch("catalog.request", side_effect=fixture_file):
            with self.assertRaisesRegex(ValueError, "screenshot .* differs from the tested fixture copy"):
                compile_catalog(ROOT, GITLAB, "test-group", verify_fixtures=True)
