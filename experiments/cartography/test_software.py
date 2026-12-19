"""Software inventory controls and all combinations with the other source packages."""

from copy import deepcopy
from itertools import combinations
import json
import os
from pathlib import Path
import tempfile
import time
import unittest
from unittest.mock import patch

from fixtures import inputs, setup
from software import R
from test_cloudflare import capture, pair, conformance

MODULE = R["adapter"]("software")
SOURCE = "https://example.invalid/repo"


def ai():
    components = {k: [dict(instance_id=k, name=k)] for k in ("agent", "model", "tool")}
    relationships = [
        dict(
            source_instance_id="agent",
            relationship_type="USES_MODEL",
            target_instance_id="model",
        ),
        dict(
            source_instance_id="agent",
            relationship_type="USES_TOOL",
            target_instance_id="tool",
        ),
    ]
    return {
        "aibom_analysis": {
            "sources": {
                SOURCE: dict(components=components, relationships=relationships)
            }
        }
    }


def plan():
    return dict(
        provider="software",
        scopes=dict(
            demo=dict(
                options=dict(format="aibom", source=SOURCE),
                minimum=dict(components=3, links=1),
                owners={k: "group:trial" for k in ("agent", "model", "tool")},
            )
        ),
    )


class Software(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.root = Path(t.name)
        self.path = self.root / "demo.json"
        self.path.write_text(json.dumps(ai()))
        env = patch.dict(os.environ, SEIKIKA_SOFTWARE_DIR=t.name)
        env.start()
        self.addCleanup(env.stop)

    def capture(self):
        return R["HOST"]["capture"](MODULE, plan())

    def test_changed_links_held_without_losing_components(self):
        with R["store"](self.root / "db") as db:
            R["publish"](db, {"software": plan()})
            raw = ai()
            raw["aibom_analysis"]["sources"][SOURCE]["relationships"].pop()
            self.path.write_text(json.dumps(raw))
            result = R["publish"](db, {"software": plan()})
            self.assertEqual(
                (result["status"], result["removed"], result["removedLinks"]),
                ("held", 0, 1),
            )

    def test_resident_software_and_ai_relations(self):
        snap = self.capture()
        raw = snap["scopes"]["demo"]
        rows = [
            r["data"]
            for r in MODULE["normalize"]("demo", raw, {})
            if isinstance(r, dict)
        ]
        objects = {r["title"]: r for r in rows}
        for title, relation in (("model", "usesModel"), ("tool", "usesTool")):
            self.assertEqual(objects["agent"][relation], [objects[title]["id"]])
        setup(
            self.root, {"software": ("demo", {k: raw[k] for k in MODULE["KINDS"]}, {})}
        )
        conformance(self, self.root, "software", plan(), snap)

    def test_wrong_target_or_stale_input(self):
        doc = ai()
        doc["aibom_analysis"]["sources"][SOURCE]["relationships"][0][
            "target_instance_id"
        ] = "missing"
        with self.assertRaises(KeyError):
            MODULE["project"](doc, "aibom", SOURCE)
        with self.assertRaises(ValueError):
            MODULE["project"](ai(), "aibom", "other")
        os.utime(self.path, (1, 1))
        with self.assertRaises(ValueError):
            list(R["HOST"]["replay"](MODULE, plan(), self.capture(), time.time()))
        self.path.write_text('{"a":1,"a":2}')
        with self.assertRaises(ValueError):
            self.capture()

    def test_duplicate_or_missing_dependency(self):
        raw = dict(
            descriptor=dict(name="syft"),
            source=dict(name=SOURCE),
            artifacts=[dict(id="x", purl="pkg:cargo/demo@1", name="demo")],
            artifactRelationships=[],
        )
        doc = deepcopy(raw)
        doc["artifacts"] *= 2
        with self.assertRaises(ValueError):
            MODULE["project"](doc, "syft", SOURCE)
        raw["artifactRelationships"] = [
            dict(type="dependency-of", parent="absent", child="x")
        ]
        with self.assertRaises(KeyError):
            MODULE["project"](raw, "syft", SOURCE)
        with self.assertRaises(ValueError):
            MODULE["project"](
                dict(ArtifactName=SOURCE, SchemaVersion=2, Results=[{}, {}]),
                "trivy",
                SOURCE,
            )

    def test_all_provider_combinations(self):
        plans = {"software": plan()}
        snaps = {"software": self.capture()}
        plans["cloudflare"], snaps["cloudflare"] = pair(capture())
        for name, (scope, raw, owners) in inputs().items():
            plans[name] = dict(
                provider=name,
                scopes={
                    scope: dict(
                        owners=owners, minimum={k: len(v) for k, v in raw.items()}
                    )
                },
            )
            snaps[name] = dict(provider=name, observed=time.time(), scopes={scope: raw})
        other = sorted(set(plans) - {"software"})
        for n in range(len(other) + 1):
            for group in combinations(other, n):
                names = ["software", *group]
                with self.subTest(names=names):
                    result = R["evaluate"](
                        {k: plans[k] for k in names}, {k: snaps[k] for k in names}
                    )
                    self.assertEqual(len(result["stamps"]), len(names))
                    self.assertEqual(
                        len(result["report"]["scores"]["software-graph"]), 3
                    )
