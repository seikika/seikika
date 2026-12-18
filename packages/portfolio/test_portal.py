"""Offline cross-checks of the package, connectors and delivered site."""
import copy
from datetime import date, timedelta
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

from build import HERE, compare, project_rows
import sys
import federate
from practices.collectors import external
from urllib.error import HTTPError

from practices.collectors.collect import download, history, insights, periods, scorecard
from emit import attach, decide, measure
from practices.collectors.golang import inspect_file
from practices.collectors.refresh import refresh

DOC = json.loads((HERE / "inputs.json").read_text())
ROW = dict(next(r for r in DOC["projects"] if r.get("id")), clo=[["a/b","1"*40,True,1,False,"code"]])


class Portfolio(unittest.TestCase):
    def test_missing(self):
        r = dict(ROW, sha="", clo=[])
        self.assertEqual(set(decide(measure(r)).values()), {"unknown"})
        r = dict(ROW, contexts=False, protected=1, security=None)
        for field in ("visibleChecks", "protectedBranch", "securityFile"):
            self.assertEqual(decide(measure(r))[field], "unknown")

    def test_member_rules(self):
        a = ["a/b", "1"*40, True, 1, False, "code"]
        b = ["a/c", "2"*40, False, 0, True, "community"]
        r = dict(ROW, clo=[a, b])
        self.assertTrue(measure(r)["membersProtected"])
        b[4] = False
        self.assertFalse(measure(r)["membersProtected"])
        self.assertTrue(measure(r, "code")["membersProtected"])
        b[1] = None
        self.assertNotIn("membersProtected", measure(r))

    def test_external_identity(self):
        self.assertIsNone(insights("not data", "other", "a/b"))
        html = '<script id="__NUXT_DATA__">' + json.dumps([
            dict(slug=1, name=2, repositories=3, archivedRepositories=4), "proj", "Project", [5], [],
            dict(url=6), "https://github.com/a/b"]) + "</script>"
        self.assertIsNone(insights(html, "other", "a/b"))
        self.assertIsNone(insights(html, "proj", "a/c"))
        self.assertEqual(insights(html, "proj", "A/B")["repos"], ["a/b"])
        doc = dict(repo=dict(name="github.com/a/b", commit="1"*40), date="2026-01-01",
                   scorecard=dict(version="v1"), score=0, checks=[dict(name="lint", score=-1)])
        self.assertIsNone(scorecard(doc, "a/c"))
        self.assertIsNone(scorecard(doc, "a/b")["checks"]["lint"])

    def test_go_signals(self):
        self.assertEqual(inspect_file("Makefile", "# go test\n\techo go vet\n\tgo test -race ./..."), {"test", "race"})
        self.assertEqual(inspect_file(".golangci.yml", "version: 2"), {"config"})
        flow = "jobs:\n  ci:\n    steps:\n    - uses: golangci/golangci-lint-action@v7\n    - run: go vet ./..."
        self.assertEqual(inspect_file(".github/workflows/test.yml", flow), {"lint", "vet"})
        self.assertIsNone(inspect_file(".github/workflows/test.yml", "{"))
        go = dict(root="go.mod", version=None, skipped=[], paths={"config": ["file"]})
        scores = decide(measure(dict(ROW, go=go)))
        self.assertEqual((scores["goVersion"], scores["goAnalysis"]), ("fail", "unknown"))

    def test_external_throttle(self):
        error = HTTPError("https://example.org", 429, "rate limited", {}, None)
        with tempfile.TemporaryDirectory() as folder, patch("practices.collectors.collect.urlopen", side_effect=error):
            dest = Path(folder) / "missing"
            self.assertFalse(download(error.url, dest))
            self.assertFalse(dest.exists())

    def test_stale_history(self):
        with tempfile.TemporaryDirectory() as folder, patch("practices.collectors.collect.subprocess.run") as run:
            cached = Path(folder) / str(ROW["id"])
            cached.write_text(json.dumps(dict(sha=ROW["sha"], end="2025-01-01")))
            run.return_value.stdout = b'{"errors":[{"type":"RATE_LIMITED"}]}'
            with self.assertRaises(RuntimeError):
                history([ROW], date(2026, 1, 1), Path(folder))
            self.assertEqual(json.loads(cached.read_text())["end"], "2025-01-01")

    def test_windows(self):
        days = [date.fromisoformat(a) + timedelta(days=i) for a, b in periods(date(2024, 5, 1))
                for i in range((date.fromisoformat(b) - date.fromisoformat(a)).days + 1)]
        self.assertEqual(len(set(days)), 360)
        self.assertEqual(days[-1], date(2024, 4, 30))

    def test_identity(self):
        current = dict(observed="2025-03-01", projects=[dict(ROW)])
        prior = dict(observed="2025-01-01", projects=[dict(ROW, clo=[], protected=False)])
        compare(current, prior)
        self.assertFalse(current["projects"][0]["prior"]["sameMembers"])
        self.assertEqual(current["projects"][0]["prior"]["results"]["protected"], "fail")
        with self.assertRaises(ValueError):
            compare(prior, current)
        with patch("practices.collectors.refresh.observe", return_value={"id": -1}), self.assertRaises(ValueError):
            list(refresh([ROW]))


    def test_tracing(self):
        from practices.collectors.languages import inspect
        files = {"go.mod": {"text": "go 1.25"}, "Makefile": {"text": "build/root/Makefile"}}
        refs = {"build/root/Makefile": {"text": "test:\n\thack/test.sh\n\t./../oops.sh"},
                "hack/test.sh": {"text": "# go vet\n./hack/test.sh\ngotestsum --raw-command -- \\\n go test ./..."}}
        direct, _ = inspect(files)
        self.assertFalse(direct["found"])
        linked, missing = inspect(files, refs)
        self.assertEqual(linked["found"], {"go.test": ["Makefile", "build/root/Makefile", "hack/test.sh"]})
        self.assertFalse(missing)
        self.assertNotIn("go.test", inspect(files, {})[0]["found"])

    def test_language_boundaries(self):
        from practices.collectors.languages import inspect
        files = {"pyproject.toml": {"text": "[project]"}, "Cargo.toml": {"text": "[package]"},
                 "package.json": {"text": '{"scripts":{"lint":"eslint .","test":"vitest"}}'},
                 ".github/workflows/a.yml": {"text": "jobs:\n  ci:\n    steps:\n    - uses: ./local"}}
        child = {"local/action.yml": {"text": "runs:\n  steps:\n  - run: |\n      cargo test\n      uv run ruff check\n      go test"}}
        result, _ = inspect(files, child)
        self.assertEqual(set(result["found"]), {"js.test", "js.lint", "rust.test", "python.lint"})
        self.assertNotIn("python.test", result["found"])

    def test_command_evidence(self):
        from practices.collectors.languages import inspect, invocation
        from emit import language_facts
        import support

        for command in ('printf "example && cargo test"', "echo pytest", "npm run test-compile",
                        "pytest --version", "tsc --help", "echo gotestsum --raw-command -- go test",
                        "cargo test-something", "python -m pytest_helper"):
            self.assertFalse(invocation(command), command)
        self.assertIn("go.test", invocation('@A="$(shell build env)" B=v go test ./...'))
        self.assertIn("go.test", invocation('wrapper env A="b" gotestsum --raw-command -- go test ./...'))
        files = {"Cargo.toml": {}, "pyproject.toml": {}, "package.json": {"text": '{"scripts":{"types":"tsc --noEmit"}}'},
                 "justfile": {"text": "# cargo test\nunit:\n    cargo test\n    cargo check\n"},
                 "tox.ini": {"text": "[other]\ncommands = pytest\n[testenv:lint]\ncommands =\n  mypy ."}}
        info, _ = inspect(files)
        info["steps"] = []
        self.assertEqual(language_facts(info, "rust")["testEntry"], "pass")
        self.assertEqual(language_facts(info, "rust", direct=True)["testEntry"], "unknown")
        self.assertEqual(language_facts(info, "rust")["analysisEntry"], "unknown")
        for lang in ("python", "js"):
            self.assertEqual(language_facts(info, lang)["analysisEntry"], "pass")
            self.assertEqual(support.summarize(info, lang, "analysis")["connected"], "source")
        self.assertEqual(language_facts(info, "python")["testEntry"], "unknown")
        files["Makefile"] = {"text": "test:\n\tcargo test"}
        self.assertEqual(inspect(files)[0]["found"]["rust.test"], ["Makefile"])
        files["tox.ini"]["text"] = "[testenv]\ncommands = python3 -m coverage run -m unittest"
        self.assertIn("python.test", inspect(files)[0]["found"])
        files["tox.ini"]["text"] = "[incomplete\ncommands = pytest"
        self.assertIn("tox.ini", inspect(files)[0]["skipped"])

    def test_steps(self):
        from practices.collectors.evidence import step_results
        step = dict(number=3, name="Run cargo test", conclusion="SKIPPED", status="COMPLETED")
        job = dict(detailsUrl=f"https://github.com/{ROW['repo']}/actions/runs/1/job/2", conclusion="SUCCESS",
                   steps=dict(nodes=[step], totalCount=41))
        raw = dict(head=dict(oid=ROW["sha"], statusCheckRollup=dict(contexts=dict(nodes=[job], totalCount=1))),
                   isPrivate=False, databaseId=ROW["id"])
        result = step_results(ROW, raw)
        self.assertTrue(result["truncated"])
        self.assertEqual(result["steps"][0][:3], ["rust.test", "SKIPPED", "SUCCESS"])
        job["detailsUrl"] = "https://github.com/other/repo/actions/runs/1/job/2"
        self.assertEqual(step_results(ROW, raw)["steps"], [])
        raw["head"]["oid"] = "other"
        with self.assertRaises(ValueError):
            step_results(ROW, raw)

    def test_archive(self):
        import timeline
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            doc = dict(observed="2025-01-01", projects=[dict(ROW, protected=False)])
            path = timeline.append(folder, doc)
            self.assertEqual(timeline.append(folder, doc), path)
            doc["projects"][0]["protected"] = True
            with self.assertRaises(ValueError):
                timeline.append(folder, doc)
            doc["observed"] = "2025-02-01"
            doc["projects"][0]["clo"] = []
            stats = timeline.history(doc, folder)
            self.assertEqual(stats[0]["paired"], 1)
            old = doc["projects"][0]["timeline"][0]
            self.assertEqual(old["results"]["protected"], "fail")
            self.assertFalse(old["sameMembers"])

    def test_display_preserves_review_limits_and_citation(self):
        import support
        item = dict(basis="Recipe delegates to a script.", reviewer="A reader",
                    date="2026-12-15", url="https://example.org/recipe")
        reviews = {"declared": item}
        info = dict(found={}, steps=[], reviews={"rust": {"testing": reviews}})
        original = copy.deepcopy(info)
        levels = support.summarize(info, "rust", "testing")
        text = list(support.describe("testing", levels, reviews))
        self.assertIn("Automated discovery found no command path", text[0])
        for key in ("basis", "reviewer", "date"):
            self.assertIn(item[key], text[1])
        self.assertEqual(text[2], item["url"])
        self.assertIn("Unknown · command path, execution, enforcement, effectiveness", text[3])
        self.assertEqual(info, original)
        levels.update(connected="source", executed="failure")
        text = list(support.describe("testing", levels, reviews))
        self.assertNotIn("no command path", text[0])
        self.assertIn("execution · failure", text[-1])

    def test_command_history_never_claims_execution(self):
        from support import history_entry
        facts = dict(testEntry="pass", analysisEntry="unknown")
        text = history_entry("2026-06-01", "abc", facts)
        self.assertEqual(text, "2026-06-01 · Test command found · Analysis command unknown · Execution unverified · abc")

    def test_subject_guard(self):
        from practices.collectors.observe import dates
        doc = dict(observed="2026-01-01", projects=[ROW])
        other = dict(observed=doc["observed"], cutoffs=dates(doc["observed"]),
                     projects={str(ROW["id"]): dict(sha="a"*40, past=[None]*3)})
        with self.assertRaises(ValueError):
            attach(doc, other)
        other["projects"][str(ROW["id"])].update(sha=ROW["sha"], reviews={"go": {}})
        with self.assertRaises(ValueError):
            attach(doc, other)


    def test_independent_evidence(self):
        import support
        info = {"steps": [["general.test", "SUCCESS"], ["go.test", "SKIPPED"]], "found": {"go.config": ["file"]}}
        result = support.summarize(info, "go", "testing")
        self.assertEqual(result["steps"], ["SKIPPED"])
        self.assertEqual(result["executed"], "unknown")
        self.assertEqual(result["enforced"], "unknown")
        self.assertEqual(support.summarize(info, "go", "analysis")["declared"], "configuration")
        doc = dict(observed="2026-12-15", projects=[dict(id=4, guide=dict(info, roots={"go": "go.mod"}), sha="a"*40)])
        item = dict(id=4, language="go", practice="testing", level="effective", edition="abc",
                    reviewer="owner", url="https://example.org/report", date="2026-11-01",
                    basis="Reviewed outcome", sha="a"*40)
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)/"reviews.json"
            path.write_text(json.dumps([item]))
            with self.assertRaisesRegex(ValueError, "metric"):
                support.bind(doc, path, {"testing":"abc"})
            item.update(metric="regressions", window="Q3", result="2 regressions")
            path.write_text(json.dumps([item]))
            with self.assertRaisesRegex(ValueError, "edition"):
                support.bind(doc, path, {"testing":"wrong"})
            support.bind(doc, path, {"testing":"abc"})
            result = support.summarize(doc["projects"][0]["guide"], "go", "testing")
            self.assertEqual((result["effective"], result["executed"]), ("reviewed", "unknown"))
            with self.assertRaisesRegex(ValueError, "Duplicate"):
                support.bind(doc, path, {"testing":"abc"})

    def test_failed_attempt(self):
        import timeline
        with tempfile.TemporaryDirectory() as tmp, patch("practices.collectors.refresh.refresh", side_effect=ValueError("private")):
            folder = Path(tmp)
            with self.assertRaises(ValueError):
                timeline.sample(folder, DOC, 7)
            self.assertFalse(list(folder.glob("*.json")))
            receipt, = (folder/"failed").glob("*.json")
            self.assertNotIn("private", receipt.read_text())

    def test_consumer_boundary(self):
        import assemble
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root/"portfolio.json").write_text('{"title":"consumer"}')
            (root/"emit.py").write_text("raise RuntimeError()")
            staged = root/"out"
            assemble.stage(root, staged)
            self.assertEqual((staged/"emit.py").read_bytes(), (HERE/"emit.py").read_bytes())
            (root/"signals.json").symlink_to(root/"portfolio.json")
            with self.assertRaisesRegex(ValueError, "regular"):
                assemble.stage(root, root/"second")

    def test_shared_repository(self):
        member = ["org/shared", "c"*40, True, 3, False, "code"]
        a = dict(name="A", clo=[member])
        b = dict(name="B", clo=[list(member)])
        doc = dict(projects=[a,b])
        self.assertEqual(federate.inventory(doc)["org/shared"]["projects"], {"A", "B"})
        b["clo"][0][1] = "a"*40
        with self.assertRaisesRegex(ValueError, "Conflicting"):
            federate.inventory(doc)

    def test_external_boundary(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            subject = dict(repo="org/lib", id=3, sha="a"*40)
            spec = dict(repository="org/lib", id=3, file="Justfile", lines={"unit":"test:"},
                        scorecards=[dict(name="external-local", kind="Repository")])
            (root/"external.yaml").write_text(json.dumps([spec]))
            definition = external.definitions(root, [subject])["org/lib"]
            receipt = external.collect(definition, b"# test:\n  test:\n")
            (root/"receipts.json").write_text(json.dumps({"org/lib":receipt}))
            self.assertEqual(external.bind(root, [subject])["org/lib"][1]["signals"], ["unit"])
            self.assertEqual(external.collect(definition,b"# test:")["matches"], {})
            for changed in [dict(subject, sha="b"*40),dict(subject, id=6)]:
                with self.assertRaises(ValueError):
                    external.bind(root, [changed])
            for invalid in [None, False, 0, -1, "3"]:
                (root/"external.yaml").write_text(json.dumps([dict(spec, id=invalid)]))
                with self.assertRaises(ValueError):
                    external.definitions(root, [dict(subject, id=invalid)])
            for change in [dict(connectors=[]),dict(file="../elsewhere"),dict(lines={"unit":"changed"})]:
                (root/"external.yaml").write_text(json.dumps([dict(spec, **change)]))
                with self.assertRaises(ValueError):
                    external.bind(root, [subject])

    def test_replacement_producer(self):
        from hashlib import sha256
        import adopt

        key = ROW["repo"].lower()
        workspace = OUT/"workspace"
        source = dict(path=federate.external_path(key).as_posix())
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            before = (workspace/source["path"]).read_bytes()
            producer = root/"producer"
            adopt.export(workspace, key, producer, "group:example")
            profile = root/"profile"
            directory = profile/"adoptions"
            directory.mkdir(parents=True)
            pin = adopt.publish(producer, directory)
            raw = pin.read_bytes()
            self.assertNotEqual(before, raw)

            def activate():
                sources = {key: source}
                # Only this test's copy gets the second producer's data.
                archived = root/source["path"]
                archived.parent.mkdir(exist_ok=True, parents=True)
                archived.write_bytes(before)
                federate.activate(profile, root, sources)
                self.assertEqual(archived.read_bytes(), before)
                return sources[key]

            active = activate()
            self.assertIn("group:example", active["title"])
            self.assertEqual((root/active["path"]).read_bytes(), raw)
            second = json.loads(raw)
            for view in second["views"].values():
                view["owner"]["owner"] = "group:competitor"
            duplicate = federate.encode(second)
            other = directory/(sha256(duplicate).hexdigest()+".json")
            other.write_bytes(duplicate)
            with self.assertRaisesRegex(ValueError, "duplicate"):
                activate()
            other.unlink()
            pin.write_bytes(raw+b" ")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                activate()
            pin.unlink()
            for field in ("scores", "scorecards", "entities", "actions", "children", "portalName"):
                changed = json.loads(raw)
                changed[field] = "untrusted"
                body = federate.encode(changed)
                other = directory/(sha256(body).hexdigest()+".json")
                other.write_bytes(body)
                with self.assertRaisesRegex(ValueError, "contract"):
                    activate()
                other.unlink()
            self.assertEqual(activate(), source)

    def test_end_to_end(self):
        with ZipFile(OUT / "practice-kit.zip") as kit:
            self.assertIn("reference.py", kit.namelist())
            self.assertIn(".seikika/seikika.yaml", kit.namelist())
        native = json.loads((OUT/"report.json").read_text())
        # Only inventory supplied by the portfolio may count as parent subjects.
        self.assertEqual({k for k, rows in native["catalog"].items() if rows}, {"CensusProject"})
        document = copy.deepcopy(DOC)
        attach(document, json.loads((HERE/"signals.json").read_text()))
        rows = list(project_rows(document, native))
        self.assertEqual(len(rows), len(DOC["projects"]))
        last = native["children"].pop()
        with self.assertRaisesRegex(ValueError, "Missing"):
            list(project_rows(document, native))
        native["children"].append(last)
        overrides = external.bind(HERE, document["projects"])
        for child in native["children"]:
            cards = child["report"]["scorecards"]
            self.assertEqual({k for k in cards if k.startswith("external-")},
                             {c["name"] for c in overrides.get(child["key"], ([],))[0]})
        scores = next(c["report"]["scores"]["language-testing"] for c in native["children"]
                      if c["report"]["scores"].get("language-testing"))
        sample = next(iter(scores))
        scores[sample] = {"level": "none", "rules": {"requirement": "fail"}}
        with self.assertRaisesRegex(ValueError, "Language decision drift"):
            list(project_rows(document, native))


if __name__ == "__main__":
    OUT = Path(sys.argv.pop(1))
    unittest.main()
