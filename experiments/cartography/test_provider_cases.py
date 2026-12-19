"""Exercise every selected service through its package and the actual report."""

import copy
from pathlib import Path
import tempfile
import time
import unittest
from unittest.mock import patch

import provider_cases as cases

pages = cases.CAT["pages"]
page = cases.page


class ProviderCases(unittest.TestCase):
    def test_two_tenants_and_owner_decisions(self):
        result = cases.compare()
        self.assertEqual(
            (result["inputStages"], result["scopes"], result["resources"]),
            (62, 124, 248),
        )
        self.assertEqual(sum(c["count"] for c in cases.CASES.values()), 122)

    def test_incomplete_and_cross_scope_pages(self):
        for source in cases.PROFILES:
            first, second = cases.synthetic(source)
            a = page(source, "east", [first], 2, after="b")
            b = page(source, "east", [second], 2, cursor="b")
            for stream in (
                [],
                [a],
                [b, a],
                [a, b, b],
                [a, dict(b, total=3)],
                [a, dict(b, account="west")],
                [a, dict(b, source="different")],
                [a, dict(b, cursor="unknown")],
                [a, dict(b, next="b")],
                [a, dict(b, items=a["items"])],
                [dict(a, items=[]), b],
                [dict(a, total=True)],
                [dict(a, extra="ignore me"), b],
            ):
                with self.subTest(source=source), self.assertRaises(ValueError):
                    pages(source, "east", stream)

    def test_unsafe_or_ambiguous_ids(self):
        for source, profile in cases.PROFILES.items():
            wrong = "7" if profile["type"] == "integer" else 7
            for value in (
                wrong,
                None,
                True,
                False,
                -1,
                {},
                [],
                1.5,
                "",
                "a/b",
                "a\nb",
                "x" * 257,
            ):
                with (
                    self.subTest(source=source, value=value),
                    self.assertRaises(ValueError),
                ):
                    pages(source, "a", [page(source, "a", [value], 1)])
            item = page(source, "a", cases.synthetic(source), 2)
            item["items"][0]["unrequested"] = "private"
            with self.assertRaises(ValueError):
                pages(source, "a", [item])
        with self.assertRaises(ValueError):
            pages("bitbucket", "a", [page("bitbucket", "a", ["{uuid}", "uuid"], 2)])
        with self.assertRaises(ValueError):
            cases.CAT["fetch"]()

    def test_plan_floors_and_scope_handoff(self):
        source = "slack"
        scope = "slack.demo"
        payload = pages(source, "demo", [page(source, "demo", ["C1"], 1)])
        plan = dict(provider="catalog", scopes={scope: dict(minimum=dict(items=1))})
        snapshot = dict(
            provider="catalog", observed=time.time(), scopes={scope: payload}
        )

        def replay(p, s):
            return list(cases.R["HOST"]["replay"](cases.CAT, p, s, time.time()))

        self.assertEqual(
            replay(plan, snapshot)[-1]["externalId"],
            "cloud-resource:catalog/slack.demo/channel/C1",
        )
        for edit in (
            dict(account="other"),
            dict(source="github"),
            dict(total=0),
            dict(items=[], total=0),
        ):
            altered = copy.deepcopy(snapshot)
            altered["scopes"][scope].update(edit)
            with self.assertRaises(ValueError):
                replay(plan, altered)
        plan["scopes"][scope]["requiredIds"] = [
            "cloud-resource:catalog/slack.demo/channel/C2"
        ]
        with self.assertRaises(ValueError):
            replay(plan, snapshot)

    def test_pin_precedes_decoding(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "tests/data" / cases.CASES["github"]["fixture"]
            path.parent.mkdir(parents=True)
            path.write_text("not Python")
            with self.assertRaisesRegex(ValueError, "fixture drift"):
                cases.fixture(Path(tmp), "github")
        with patch("builtins.exec", side_effect=AssertionError("fixture executed")):
            self.assertEqual(
                cases.projected(
                    b'raise Exception()\nROWS=[{"id": 7}]', "github", "ROWS", "id"
                ),
                [7],
            )
        with self.assertRaises(ValueError):
            cases.projected(b'ROWS=[{"id": f()}]', "github", "ROWS", "id")

    def test_equal_counts_cannot_hide_a_substitution(self):
        plan, snapshot, wanted = cases.inventory()
        ids = wanted["github.east"]
        ids[0] = ids[0] + "-different"
        with (
            patch.object(cases, "inventory", return_value=(plan, snapshot, wanted)),
            self.assertRaisesRegex(ValueError, "identity mismatch"),
        ):
            cases.compare()
