import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from collect import ROOT, SITE, Artifact, cargo_metadata, measure, metadata_gaps, readme_links
from verify import CARD, check


class DistributionTest(unittest.TestCase):
    def test_inheritance_and_wrong_repository(self):
        with TemporaryDirectory(dir=ROOT / "target") as folder:
            manifest = Path(folder) / "Cargo.toml"
            manifest.write_text(
                '[package]\nname="sample"\npublish.workspace=true\nrepository.workspace=true\n'
            )
            package = cargo_metadata(manifest, {"publish": False, "repository": "https://example.org"})
            self.assertFalse(package["publish"])
            artifact = Artifact("sample", "cargo", manifest, "", package)
            self.assertEqual(len(metadata_gaps(artifact, SITE + "/start/")), 2)

    def test_hidden_links_are_not_instructions(self):
        link = "[Run a check](https://seikika.com/start/)"
        examples = [f"<!-- {link} -->", f"`{link}`", f"~~~md\n{link}\n~~~", "!" + link]
        self.assertEqual(list(readme_links("\n".join(examples))), [])

    def test_wrong_guide_and_wrong_package(self):
        with TemporaryDirectory(dir=ROOT / "target") as folder:
            root = Path(folder)
            page = root / "start/index.html"
            page.parent.mkdir()
            manifest = root / "action.yml"
            target = "https://github.com/seikika/seikika/tree/main/actions/setup"
            artifact = Artifact(
                "actions/setup",
                "action",
                manifest,
                target,
                {"name": "setup", "description": "Install", "runs": {"using": "composite"}},
            )
            entry = {"guide": "/start/", "task": "Run a check", "url": target}
            readme = root / "README.md"
            readme.write_text("[Run a check](https://seikika.com/start/)")

            def score():
                return measure(artifact, entry, root, "1.0.0")

            self.assertTrue(score()["guideGaps"])
            page.write_text(
                f'<link rel="canonical" href="{SITE}/start/"><a href="{target}">Footer</a><main><a href="{target}-wrong">Other</a></main>'
            )
            self.assertFalse(score()["guideGaps"])
            self.assertTrue(score()["adoptionGaps"])
            page.write_text(page.read_text().replace("-wrong", ""))
            self.assertFalse(score()["adoptionGaps"])
            readme.write_text("[Click here](https://seikika.com/start/)")
            self.assertTrue(score()["adoptionGaps"])
            page.write_text(page.read_text().replace(SITE, "https://preview.example"))
            self.assertTrue(score()["guideGaps"])

    def test_gate_rejects_missing_subjects_skips_fixtures_and_unknowns(self):
        report = {
            "fixtures": False,
            "skippedConnectors": [],
            "results": {CARD: {"a": {"level": "gold"}}},
        }
        self.assertEqual(check(report, {"a"}), [])
        with self.assertRaises(ValueError):
            check(report, {"a", "b"})
        for change in ({"fixtures": True}, {"skippedConnectors": ["distribution"]}):
            with self.assertRaises(ValueError):
                check(report | change, {"a"})
        report["results"][CARD]["a"]["level"] = "unknown"
        self.assertEqual(check(report, {"a"}), ["a"])


if __name__ == "__main__":
    unittest.main()
