import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from collect import ROOT, SITE, Artifact, cargo_metadata, checkout_gaps, measure, metadata_gaps, readme_links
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
                return measure(artifact, entry, root, {"version": "1.0.0"}, "abc")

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

    def test_a_checkout_shows_a_wrong_link_before_the_site_is_built(self):
        with TemporaryDirectory(dir=ROOT / "target") as folder:
            path = Path(folder) / "seikika-package.yaml"
            name = path.parent.name
            artifact = Artifact("packages/" + name, "package", path, "https://listing", {"name": name})
            entry = {"guide": "/packages/new/", "task": "Run a check", "url": "https://listing"}
            readme = path.parent / "README.md"
            for text, gaps in [
                ("[Run a check](https://seikika.com/packages/new/)", 0),
                ("[Run a check](https://seikika.com/next/packages/new/)", 0),
                ("[Click here](https://seikika.com/packages/new/)", 1),
                ("[Run a check](https://seikika.com/other/)", 1),
            ]:
                readme.write_text(text)
                self.assertEqual(len(checkout_gaps(artifact, entry)), gaps, text)

    def test_package_promotion_requires_the_published_guide_and_tag(self):
        with TemporaryDirectory(dir=ROOT / "target") as folder:
            root = Path(folder)
            manifest = root / "sample/seikika-package.yaml"
            manifest.parent.mkdir()
            target = "https://github.com/seikika/seikika/tree/main/packages/sample"
            artifact = Artifact("packages/sample", "package", manifest, target, {"name": "sample"})
            entry = {"guide": "/packages/sample/", "task": "Run a check", "url": target}
            release = {"version": "1.0.0", "packages": ["other"]}
            (manifest.parent / "README.md").write_text(
                f"[Run a check]({SITE}/next/packages/sample/)\n[Run a check]({SITE}/packages/sample/)"
            )

            def score():
                return measure(artifact, entry, root, release, "abc")

            def build(prefix, ref):
                route = prefix + entry["guide"]
                page = root / route[1:] / "index.html"
                page.parent.mkdir(parents=True, exist_ok=True)
                source = target.replace("/main/", f"/{ref}/")
                page.write_text(
                    f'<link rel="canonical" href="{SITE}{route}"><main><a href="{source}">Source</a></main>'
                )

            build("/next", "old")
            self.assertTrue(score()["adoptionGaps"])
            build("/next", "abc")
            self.assertFalse(score()["guideGaps"] or score()["adoptionGaps"])
            release["packages"].append("sample")
            self.assertTrue(score()["guideGaps"])
            build("", "abc")
            self.assertTrue(score()["adoptionGaps"])
            build("", "v1.0.0")
            self.assertFalse(score()["guideGaps"] or score()["adoptionGaps"])

    def test_a_new_connector_needs_the_stable_guide_from_its_first_release(self):
        with TemporaryDirectory(dir=ROOT / "target") as folder:
            root = Path(folder)
            target = "https://crates.io/crates/seikika-connector-sample"
            artifact = Artifact("seikika-connector-sample", "cargo", root / "Cargo.toml", target, {})
            entry = {"guide": "/connectors/sample/", "task": "Run a check", "url": target}
            release = {"version": "1.0.0", "binaries": []}
            readme = root / "README.md"
            readme.write_text(f"[Run a check]({SITE}/connectors/sample/)")

            def gaps():
                measured = measure(artifact, entry, root, release, "abc")
                return measured["guideGaps"] or measured["adoptionGaps"]

            def build(route):
                page = root / route[1:] / "index.html"
                page.parent.mkdir(parents=True)
                page.write_text(
                    f'<link rel="canonical" href="{SITE}{route}"><main><a href="{target}">Crate</a></main>'
                )

            self.assertTrue(gaps())
            build("/next/connectors/sample/")
            self.assertFalse(gaps())
            readme.write_text(f"[Run a check]({SITE}/next/connectors/sample/)")
            self.assertTrue(gaps())
            readme.write_text(f"[Run a check]({SITE}/connectors/sample/)")
            release["binaries"].append(artifact.name)
            self.assertTrue(gaps())
            build("/connectors/sample/")
            self.assertFalse(gaps())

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
