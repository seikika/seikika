"""Exercise both the public projection and the files a reader actually receives."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest import TestCase, main, mock, skipUnless
from zipfile import ZipFile

import yaml
from build import build, local_portal, project
from check import repository, workflow


class PublicTests(TestCase):
    def test_incomplete(self):
        self.assertEqual(workflow(dict(audited=False, findings=[]))["status"], "unknown")
        self.assertEqual(workflow(dict(audited=True))["status"], "unknown")
        self.assertEqual(workflow(dict(audited=True, findings=[]))["status"], "pass")
        rules = {"has-codeowners": "pass"}
        self.assertEqual(repository(dict(rules=rules))["ownership"]["status"], "unknown")
        rules["codeowners-catch-all"] = "fail"
        self.assertEqual(repository(dict(rules=rules))["ownership"]["status"], "fail")
        self.assertEqual(repository(dict(level="skipped", rules=rules))["ownership"]["status"], "unknown")

    def test_scope(self):
        key = "repository:seikika/seikika"
        fields = dict(visibility="public", githubId=1463178113, scanned=True, commit="a" * 40)
        card, = yaml.safe_load(local_portal())["scorecards"]
        data = dict(catalog={"Repository": [key]}, entities={key: dict(fields=fields)},
                    scorecards={"repo-hygiene": dict(rules={r["name"]: r for r in card["rules"]})},
                    scores={"repo-hygiene": {key: dict(rules={"has-readme": "pass"})}})
        self.assertEqual(project(data)["results"][key]["role"], "Product")
        fields.update(githubId=0, commit=None)
        row = project(data)["results"][key]
        self.assertEqual(row["role"], "Unclassified")
        self.assertEqual(row["practices"]["readme"]["status"], "unknown")
        fields.update(visibility="private")
        with self.assertRaisesRegex(ValueError, "public repository"):
            project(data)


class KitTests(TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.repo = self.root / "app"
        self.repo.mkdir()
        with mock.patch.dict(os.environ, {"SEIKIKA_ORG_REPORT_DATA": ""}):
            build(self.root)
        with ZipFile(self.root / "kit.zip") as kit:
            kit.extractall(self.repo / ".public-practices")

    def check(self, mode, path, expected):
        result = subprocess.run([sys.executable, ".public-practices/check.py", mode, path],
                                cwd=self.repo, capture_output=True)
        self.assertEqual(result.returncode, expected, result.stderr)
        return json.loads(result.stdout)["results"]

    def test_workspace(self):
        subprocess.run(["git", "init", "-q"], cwd=self.repo, check=True)
        for path, text in [("README.md", "Welcome"), ("LICENSE", "You may use, copy and share this work."), ("CODEOWNERS", "* @acme/reviewers")]:
            (self.repo / path).write_text(text + "\n")
            subprocess.run(["git", "add", path], cwd=self.repo, check=True)
        output = self.root / "web"
        subprocess.run(["seikika", "report", ".public-practices/portal", "-o", "web", "--out", output],
                       cwd=self.repo, check=True)
        path = output / "report.json"
        self.assertEqual({r["status"] for r in self.check("report", path, 0).values()}, {"pass"})
        data = json.loads(path.read_bytes())
        data["scorecards"]["repo-hygiene"]["rules"]["has-readme"]["check"] = "true"
        path.write_text(json.dumps(data))
        self.assertEqual(self.check("report", path, 2)["readme"]["status"], "unknown")

    @skipUnless(shutil.which("zizmor"), "requires the pinned workflow auditor")
    def test_workflow(self):
        path = self.repo / "ci.yml"
        self.assertEqual(self.check("workflow", path, 2)["workflows"]["status"], "unknown")
        for step, expected in [("run: echo hello", 0), ("uses: actions/checkout@v4", 1)]:
            path.write_text("on: push\npermissions: {}\njobs:\n  ci:\n    runs-on: ubuntu-latest\n    steps:\n      - " + step + "\n")
            self.check("workflow", path, expected)


if __name__ == "__main__":
    main()
