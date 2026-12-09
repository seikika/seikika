#!/usr/bin/env python3
"""Tests for scripts/friction.py against an in-memory GitHub, and the agreement between the
script, its issue form and its design doc.

    python3 scripts/test_friction.py        # mise run check:friction
"""

import contextlib
import importlib.util
import io
import re
import tempfile
import unittest
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("friction", ROOT / "scripts/friction.py")
friction = importlib.util.module_from_spec(spec)
spec.loader.exec_module(friction)

KEY = "tools/ci-tools-reinstalls"


class FakeGitHub:
    """The REST calls friction.py makes, over dictionaries. `before_create` runs before an issue
    is opened, to stand in for another session opening one at the same moment."""

    repo = "owner/name"

    def __init__(self):
        self.issues, self.comments, self.labels = {}, [], {}
        self.calls, self.before_create, self.after_create, self.fail = [], None, None, None

    def add(self, body, state="open", state_reason=None, labels=("friction",), title="t", pull=False):
        number = max(self.issues, default=0) + 1
        self.issues[number] = {"number": number, "title": title, "body": body, "state": state, "comments": 0,
                               "state_reason": state_reason, "labels": [{"name": n} for n in labels]}
        if pull:
            self.issues[number]["pull_request"] = {}
        return number

    def api(self, method, path, body=None):
        self.calls.append((method, path))
        if self.fail and self.fail(method, path):
            self.fail = None
            raise friction.GitHubError(f"{method} {path}: 502")
        path, _, query = path.replace("{repo}", self.repo).partition("?")
        query = dict(urllib.parse.parse_qsl(query))
        parts = path.split("/")
        if method == "GET" and path == f"repos/{self.repo}/issues":
            chosen = [i for n, i in sorted(self.issues.items())
                      if query["labels"] in {label["name"] for label in i["labels"]}]
            page, size = int(query["page"]), int(query["per_page"])
            return chosen[(page - 1) * size:page * size]
        if method == "GET" and path == "search/issues":
            words = query["q"].split()[2:]
            return {"items": [i for i in self.issues.values()
                              if all(w in (i["title"] + i["body"]).lower() for w in words)]}
        if method == "POST" and path == f"repos/{self.repo}/issues":
            if self.before_create:
                self.before_create()
            number = self.add(body["body"], labels=body["labels"], title=body["title"])
            if self.after_create:
                self.after_create()
            return {"number": number}
        if method == "GET" and path == f"repos/{self.repo}/labels":
            page = int(query["page"])
            return list(self.labels.values())[(page - 1) * 100:page * 100]
        if method == "POST" and path == f"repos/{self.repo}/labels":
            self.labels[body["name"]] = dict(body)
            return body
        if method == "PATCH" and parts[3] == "labels":
            name = urllib.parse.unquote(parts[4])
            self.labels[name].update(body)
            return self.labels[name]
        issue = self.issues[int(parts[4])]
        tail = parts[5] if len(parts) > 5 else None
        if method == "GET" and tail == "comments":
            page = int(query["page"])
            mine = [{"body": text} for n, text in self.comments if n == issue["number"]]
            return mine[(page - 1) * 100:page * 100]
        if method == "POST" and tail == "comments":
            self.comments.append((issue["number"], body["body"]))
            issue["comments"] += 1
        elif method == "POST" and tail == "labels":
            issue["labels"] += [{"name": n} for n in body["labels"]]
        elif method == "DELETE" and tail == "labels":
            name = urllib.parse.unquote(parts[6])
            issue["labels"] = [label for label in issue["labels"] if label["name"] != name]
        elif method == "GET" and tail is None:
            return issue
        elif method == "PATCH" and tail is None:
            issue.update(body)
        else:
            raise AssertionError(f"unexpected {method} {path}")
        return {}


def body(key=KEY, layer="maintainer"):
    return friction.body_for(key, layer, "What happened.")


def names(issue):
    return sorted(label["name"] for label in issue["labels"])


class Report(unittest.TestCase):
    def test_a_new_key_opens_one_labelled_issue_that_find_then_returns(self):
        gh = FakeGitHub()
        self.assertEqual(friction.report(gh, KEY, "maintainer", "Title", "What happened."), ("opened", 1))
        self.assertEqual(names(gh.issues[1]), ["area:tools", "friction", "layer:maintainer"])
        self.assertTrue(gh.issues[1]["body"].startswith(f"Friction-Key: {KEY}\nLayer: maintainer\n\n"))
        self.assertEqual([i["number"] for i in friction.find(gh, KEY)], [1])
        self.assertEqual(friction.find(gh, "tools/another-key"), [])

    def test_a_second_sighting_comments_instead_of_opening_and_is_counted(self):
        gh = FakeGitHub()
        gh.add(body())
        self.assertEqual(friction.sightings(gh, gh.issues[1]), 1)
        self.assertEqual(friction.report(gh, KEY, "maintainer", "Title", "Again."), ("commented on", 1))
        gh.comments.append((1, "A maintainer's question, not a sighting."))
        gh.issues[1]["comments"] += 1
        self.assertEqual(len(gh.issues), 1)
        self.assertEqual(gh.comments[0], (1, "Seen again.\n\nAgain.\n"))
        self.assertEqual(friction.sightings(gh, gh.issues[1]), 2)

    def test_a_fix_that_did_not_hold_reopens_the_issue(self):
        gh = FakeGitHub()
        gh.add(body(), state="closed", state_reason="completed")
        self.assertEqual(friction.report(gh, KEY, "maintainer", "Title", "Back."), ("reopened", 1))
        self.assertEqual((gh.issues[1]["state"], gh.issues[1]["state_reason"]), ("open", "reopened"))
        self.assertTrue(gh.comments[0][1].startswith("Recurred after the fix."))

    def test_a_decision_not_to_fix_stays_closed_and_gets_the_evidence(self):
        gh = FakeGitHub()
        gh.add(body(), state="closed", state_reason="not_planned")
        self.assertEqual(friction.report(gh, KEY, "maintainer", "Title", "Still."), ("commented on", 1))
        self.assertEqual(gh.issues[1]["state"], "closed")

    def test_the_later_of_two_simultaneous_reports_closes_as_a_duplicate(self):
        gh = FakeGitHub()
        gh.before_create = lambda: gh.add(body())  # another session wins the race as #1
        self.assertEqual(friction.report(gh, KEY, "maintainer", "Title", "Mine."), ("commented on", 1))
        self.assertEqual(gh.issues[2]["state"], "closed")
        self.assertIn("duplicate", names(gh.issues[2]))
        self.assertIn((2, "Duplicate of #1."), gh.comments)
        self.assertIn((1, "Seen again.\n\nMine.\n"), gh.comments)

    def test_the_earlier_of_two_simultaneous_reports_stays_open(self):
        gh = FakeGitHub()
        gh.after_create = lambda: gh.add(body())  # the other session opens #2 after this #1
        self.assertEqual(friction.report(gh, KEY, "maintainer", "Title", "Mine."), ("opened", 1))
        self.assertEqual(gh.issues[1]["state"], "open")
        self.assertEqual(gh.comments, [])

    def test_a_sighting_goes_to_the_open_issue_and_never_to_a_closed_duplicate(self):
        gh = FakeGitHub()
        gh.add(body(), state="closed", state_reason="completed")
        gh.add(body())
        self.assertEqual(friction.report(gh, KEY, "maintainer", "T", "x"), ("commented on", 2))
        gh = FakeGitHub()
        gh.add(body(), state="closed", state_reason="not_planned")
        gh.add(body(), state="closed", state_reason="not_planned", labels=["friction", "duplicate"])
        self.assertEqual(friction.report(gh, KEY, "maintainer", "T", "x"), ("commented on", 1))

    def test_a_key_merged_into_another_follows_its_duplicate_comment(self):
        gh = FakeGitHub()
        gh.add(body("tools/first-key"))
        gh.add(body(), state="closed", state_reason="not_planned", labels=["friction", "duplicate"])
        gh.comments.append((2, "Duplicate of #1."))
        gh.issues[2]["comments"] = 1
        self.assertEqual(friction.report(gh, KEY, "maintainer", "T", "x"), ("commented on", 1))
        self.assertEqual(len(gh.issues), 2)
        gh = FakeGitHub()
        gh.add(body(), state="closed", state_reason="not_planned", labels=["friction", "duplicate"])
        self.assertEqual(friction.report(gh, KEY, "maintainer", "T", "x"), ("commented on", 1))
        self.assertEqual(len(gh.issues), 1)

    def test_a_chain_of_merges_is_followed_and_a_dead_link_stops_at_the_last_issue(self):
        gh = FakeGitHub()
        gh.add(body("tools/first-key"))
        for number, into in ((2, 1), (3, 2)):  # #2 merged into #1 by hand; #3 lost a race to #2
            gh.add(body(), state="closed", state_reason="not_planned", labels=["friction", "duplicate"])
            gh.comments.append((number, f"Duplicate of #{into}."))
            gh.issues[number]["comments"] = 1
        self.assertEqual(friction.report(gh, KEY, "maintainer", "T", "x"), ("commented on", 1))
        gh = FakeGitHub()
        gh.add(body(), state="closed", state_reason="not_planned", labels=["friction", "duplicate"])
        gh.comments.append((1, "Duplicate of #99."))
        gh.issues[1]["comments"] = 1
        gh.fail = lambda method, path: method == "GET" and path.endswith("/issues/99")
        self.assertEqual(friction.report(gh, KEY, "maintainer", "T", "x"), ("commented on", 1))

    def test_a_retry_after_a_failed_comment_posts_it_once(self):
        gh = FakeGitHub()
        gh.add(body(), state="closed", state_reason="completed")
        gh.fail = lambda method, path: method == "POST" and path.endswith("/comments")
        with self.assertRaises(friction.GitHubError):
            friction.report(gh, KEY, "maintainer", "T", "Back.")
        self.assertEqual((gh.issues[1]["state"], gh.comments), ("open", []))
        self.assertEqual(friction.report(gh, KEY, "maintainer", "T", "Back."), ("commented on", 1))
        self.assertEqual(len(gh.comments), 1)

    def test_dry_run_reads_and_writes_nothing(self):
        gh = FakeGitHub()
        self.assertEqual(friction.report(gh, KEY, "maintainer", "T", "x", dry_run=True), ("would open", None))
        gh.add(body())
        self.assertEqual(friction.report(gh, KEY, "maintainer", "T", "x", dry_run=True), ("would comment on", 1))
        self.assertFalse([call for call in gh.calls if call[0] != "GET"])

    def test_keys_and_layers_are_checked_before_any_call(self):
        gh = FakeGitHub()
        for key in ["tools", "nowhere/a-slug", "tools/AB", "tools/x", "tools/trailing-"]:
            with self.assertRaises(ValueError, msg=key):
                friction.report(gh, key, "maintainer", "T", "x")
        with self.assertRaises(ValueError):
            friction.report(gh, KEY, "admin", "T", "x")
        self.assertEqual(gh.calls, [])


class Reading(unittest.TestCase):
    def test_a_form_rendered_body_gives_its_key_and_layer(self):
        rendered = "### Friction-Key\n\ntools/ci-tools-reinstalls\n\n### Layer\n\nmaintainer\n\n### What happened\n\nx"
        self.assertEqual(friction.field(rendered, "Friction-Key"), KEY)
        self.assertEqual(friction.field(rendered, "Layer"), "maintainer")
        self.assertIsNone(friction.field("no key here", "Friction-Key"))
        for crlf in (rendered.replace("\n", "\r\n"), body().replace("\n", "\r\n")):
            self.assertEqual(friction.field(crlf, "Friction-Key"), KEY)
            self.assertEqual(friction.field(crlf, "Layer"), "maintainer")

    def test_issues_are_read_past_one_page_and_pull_requests_are_dropped(self):
        gh = FakeGitHub()
        for _ in range(150):
            gh.add(body("tools/other-key"))
        gh.add(body(), pull=True)
        last = gh.add(body())
        self.assertEqual(len(friction.friction_issues(gh)), 151)
        self.assertEqual([i["number"] for i in friction.find(gh, KEY)], [last])

    def test_similar_searches_the_slug_words(self):
        gh = FakeGitHub()
        gh.add(body("tools/other-key"), title="ci-tools reinstalls everything")
        self.assertEqual([i["number"] for i in friction.similar(gh, KEY)], [1])

    def test_find_exits_one_when_the_key_has_no_issue(self):
        gh = FakeGitHub()
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(friction.main(["find", KEY], gh=gh), 1)
            gh.add(body())
            self.assertEqual(friction.main(["find", KEY], gh=gh), 0)
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(friction.main(["find", "bad"], gh=gh), 2)


class Labels(unittest.TestCase):
    def test_labels_are_created_once_and_updated_when_they_drift(self):
        gh = FakeGitHub()
        gh.labels["bug"] = {"name": "bug", "color": "000000", "description": "x"}
        self.assertEqual(friction.ensure_labels(gh, dry_run=True)[0], "create friction")
        self.assertEqual(set(gh.labels), {"bug"})
        created = friction.ensure_labels(gh)
        self.assertEqual(len(created), len(friction.KINDS) + len(friction.LAYERS) + len(friction.AREAS))
        self.assertIn("create health", created)
        # GitHub refuses a label description over 100 characters (HTTP 422).
        self.assertEqual([n for n, (_, d) in friction.wanted_labels().items() if len(d) > 100], [])
        self.assertEqual(friction.ensure_labels(gh), [])
        gh.labels["area:ci"]["color"] = "ffffff"
        self.assertEqual(friction.ensure_labels(gh), ["update area:ci"])
        self.assertEqual(gh.labels["bug"]["color"], "000000")


class Audit(unittest.TestCase):
    def test_audit_names_each_problem_and_fix_sets_labels_from_the_body(self):
        gh = FakeGitHub()
        good = gh.add(body(), labels=["friction", "area:tools", "layer:maintainer"])
        mislabelled = gh.add(body("ci/slow-job", "operator"), labels=["friction", "area:tools", "layer:user"])
        gh.add("no key", labels=["friction"])
        gh.add(body(), labels=["friction", "area:tools", "layer:maintainer"])
        gh.add(body(), state="closed", labels=["friction", "duplicate"])
        problems = friction.audit(gh)
        self.assertTrue(any(p.startswith(f"#{mislabelled}: labels") for p in problems), problems)
        self.assertTrue(any(p.startswith("#3:") and "AREA/slug" in p for p in problems), problems)
        self.assertIn(f"{KEY}: open in #{good}, #4; close the later ones as duplicates", problems)
        self.assertEqual(len(problems), 3)
        friction.audit(gh, fix=True)
        self.assertEqual(names(gh.issues[mislabelled]), ["area:ci", "friction", "layer:operator"])


class Health(unittest.TestCase):
    """`--kind health`: the same lookup rules, under the `health` label and a `Finding-Key:` line."""

    HEALTH = friction.KINDS["health"]

    def test_review_severity_is_recorded_per_sighting(self):
        gh = FakeGitHub()
        with tempfile.TemporaryDirectory() as directory:
            evidence = Path(directory) / "body"
            evidence.write_text("Review evidence.", encoding="utf-8")
            args = ["report", "--key", "security/release-check", "--layer", "maintainer",
                    "--title", "Check", "--body-file", str(evidence)]
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(friction.main([*args, "--severity", "high"], gh=gh), 2)
                self.assertEqual(gh.calls, [])
                for severity in ("high", "medium"):
                    self.assertEqual(friction.main([*args, "--kind", "health", "--severity", severity], gh=gh), 0)
        self.assertIn("Severity: high\n\nReview evidence.", gh.issues[1]["body"])
        self.assertEqual(gh.comments, [(1, "Seen again.\n\nSeverity: medium\n\nReview evidence.\n")])

    def test_a_finding_opens_a_health_issue_keyed_by_finding_key(self):
        gh = FakeGitHub()
        self.assertEqual(friction.report(gh, "code/token-compare", "maintainer", "T", "Seen.", kind=self.HEALTH),
                         ("opened", 1))
        self.assertEqual(names(gh.issues[1]), ["area:code", "health", "layer:maintainer"])
        self.assertTrue(gh.issues[1]["body"].startswith("Finding-Key: code/token-compare\nLayer: maintainer\n"))
        self.assertEqual(friction.report(gh, "code/token-compare", "maintainer", "T", "Again.", kind=self.HEALTH),
                         ("commented on", 1))

    def test_the_kinds_are_separate_namespaces(self):
        gh = FakeGitHub()
        gh.add(body(), labels=["friction", "area:tools", "layer:maintainer"])
        gh.add(friction.body_for(KEY, "maintainer", "x"), labels=["health"])  # a friction key under the wrong label
        self.assertEqual(friction.find(gh, KEY, self.HEALTH), [])
        self.assertEqual([i["number"] for i in friction.find(gh, KEY)], [1])
        self.assertEqual(friction.report(gh, KEY, "maintainer", "T", "x", kind=self.HEALTH), ("opened", 3))

    def test_audit_reads_only_the_kinds_issues(self):
        gh = FakeGitHub()
        gh.add("no key", labels=["friction"])
        gh.add(friction.body_for("tests/fuzz-noop", "maintainer", "x", self.HEALTH), labels=["health"])
        self.assertEqual(friction.audit(gh, kind=self.HEALTH),
                         ["#2: labels should add ['area:tests', 'layer:maintainer'] and remove []"])
        friction.audit(gh, fix=True, kind=self.HEALTH)
        self.assertEqual(names(gh.issues[2]), ["area:tests", "health", "layer:maintainer"])
        self.assertEqual(names(gh.issues[1]), ["friction"])

    def test_the_command_line_takes_the_kind_before_or_after_the_command(self):
        gh = FakeGitHub()
        with tempfile.TemporaryDirectory() as tmp:
            text = Path(tmp, "body.md")
            text.write_text("Found.\n", encoding="utf-8")
            argv = ["--kind", "health", "report", "--key", "security/npm-advisories", "--layer", "maintainer",
                    "--title", "T", "--body-file", str(text)]
            with contextlib.redirect_stdout(io.StringIO()) as out:
                self.assertEqual(friction.main(argv, gh=gh), 0)
            self.assertEqual(out.getvalue(), "opened #1\n")
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(friction.main(["--kind", "health", "find", "security/npm-advisories"], gh=gh), 0)
                self.assertEqual(friction.main(["find", "security/npm-advisories"], gh=gh), 1)
                self.assertEqual(friction.main(["find", "security/npm-advisories", "--kind", "health"], gh=gh), 0)


class Agreement(unittest.TestCase):
    """The issue form and the design doc list exactly the script's layers and areas."""

    def test_the_issue_form_offers_every_layer_and_names_every_area(self):
        form = (ROOT / ".github/ISSUE_TEMPLATE/friction.yml").read_text(encoding="utf-8")
        layer = form[form.index("id: layer"):].split("- type:")[0]
        flow = re.search(r"options: \[([^\]]*)\]", layer)  # yamark writes short lists inline
        options = flow.group(1).split(", ") if flow else re.findall(r"(?m)^\s+- ([a-z-]+)$", layer)
        self.assertEqual(options, list(friction.LAYERS))
        for area in friction.AREAS:
            self.assertRegex(form, rf"`{area}`")
        self.assertRegex(form, r"(?m)^labels: \[friction\]$")

    def test_the_design_doc_tables_list_the_same_labels(self):
        doc = (ROOT / "docs/design/friction-reports.md").read_text(encoding="utf-8")
        self.assertEqual(re.findall(r"(?m)^\| `area:([a-z-]+)` \|", doc), list(friction.AREAS))
        self.assertEqual(re.findall(r"(?m)^\| `layer:([a-z-]+)` \|", doc), list(friction.LAYERS))

    def test_a_body_file_round_trips_through_the_command_line(self):
        gh = FakeGitHub()
        with tempfile.TemporaryDirectory() as tmp:
            text = Path(tmp, "body.md")
            text.write_text("What happened.\n", encoding="utf-8")
            argv = ["report", "--key", KEY, "--layer", "maintainer", "--title", "T", "--body-file", str(text)]
            with contextlib.redirect_stdout(io.StringIO()) as out:
                self.assertEqual(friction.main(argv, gh=gh), 0)
        self.assertEqual(out.getvalue(), "opened #1\n")


if __name__ == "__main__":
    unittest.main()
