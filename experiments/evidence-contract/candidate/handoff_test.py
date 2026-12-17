"""Exercise the Actions handoff offline, including a ZIP made by a wrong run."""

import hashlib
import io
import json
import os
import stat
import tempfile
import unittest
import zipfile
from datetime import datetime, timezone
from pathlib import Path
from unittest.mock import patch

import handoff


def archive(name, body, extra=False):
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w", zipfile.ZIP_DEFLATED) as out:
        out.writestr(name, body)
        if extra:
            out.writestr("other", "unexpected")
    return data.getvalue()


class Exchange(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        self.dest = root / "verified"
        repo = {"id": 21, "full_name": "org/example"}
        pr = {"number": 17, "head": {"repo": repo, "sha": "a" * 40},
              "base": {"repo": repo, "sha": "b" * 40}}
        event = root / "event.json"
        event.write_text(json.dumps({"pull_request": pr}))
        self.pr = pr
        self.pages = dict(id=25, run_attempt=3, event="pull_request",
                          path=".github/workflows/pages.yml", head_sha="a" * 40,
                          repository=repo, head_repository=repo, pull_requests=[pr],
                          status="completed", conclusion="success")
        self.runs = [self.pages]
        self.meta = {}
        self.zip = {}
        self.start = patch.dict(os.environ, {
            "GITHUB_REPOSITORY": "org/example", "GITHUB_REPOSITORY_ID": "21",
            "GITHUB_EVENT_NAME": "pull_request", "GITHUB_EVENT_PATH": str(event),
            "GITHUB_SHA": "c" * 40, "GITHUB_RUN_ID": "24", "GITHUB_RUN_ATTEMPT": "1",
            "GITHUB_JOB": "rust-self-portal", "CI_ARTIFACT_ID": "100", "CI_ATTEMPT": "1",
        })
        self.start.start()
        self.addCleanup(self.start.stop)
        for number, name, source in [(100, "observation.json", "ci"), (101, "live.json", "pages")]:
            if source == "pages":
                os.environ.update(GITHUB_RUN_ID="25", GITHUB_RUN_ATTEMPT="3", GITHUB_JOB="build")
            path = root / name
            path.write_text('["sample"]\n')
            handoff.wrap(path)
            self.meta[number] = dict(
                created_at=datetime.now(timezone.utc).isoformat(),
                id=number, name=f"candidate-{source}-{os.environ['GITHUB_RUN_ID']}-{os.environ['GITHUB_RUN_ATTEMPT']}",
                workflow_run=dict(id=int(os.environ["GITHUB_RUN_ID"]), repository_id=21,
                                  head_repository_id=21, head_sha="a" * 40), expired=False,
            )
            self.store(number, archive(name, path.read_bytes()))
        os.environ.update(GITHUB_RUN_ID="24", GITHUB_RUN_ATTEMPT="2", GITHUB_JOB="shadow",
                          CI_DIGEST=self.meta[100]["digest"].removeprefix("sha256:"))

    def store(self, number, data):
        self.zip[number] = data
        self.meta[number].update(size_in_bytes=len(data), digest="sha256:" + hashlib.sha256(data).hexdigest())

    def api(self, endpoint):
        self.assertTrue(endpoint.startswith("repos/org/example/actions/"))
        if "/workflows/pages.yml/runs?" in endpoint:
            self.assertIn("head_sha=" + "a" * 40, endpoint)
            return json.dumps(dict(total_count=len(self.runs), workflow_runs=self.runs)).encode()
        if "/runs/25/artifacts?" in endpoint:
            return json.dumps(dict(total_count=1, artifacts=[self.meta[101]])).encode()
        if endpoint.endswith("/artifacts/100"):
            return json.dumps(self.meta[100]).encode()
        if endpoint.endswith("/zip"):
            return self.zip[int(endpoint.split("/")[-2])]
        self.fail(endpoint)

    def reject(self):
        with self.assertRaises(ValueError):
            handoff.fetch(self.dest, self.api)
        self.assertFalse(self.dest.exists())

    def test_separate_attempts_and_exact_bytes(self):
        handoff.fetch(self.dest, self.api)
        for name in ["live.json", "observation.json"]:
            self.assertEqual((self.dest / name).read_bytes(), b'["sample"]\n')

    def test_pending_pages_uses_exact_artifact_after_publication(self):
        seen = 0

        def delayed(endpoint):
            nonlocal seen
            if "/runs/25/artifacts?" in endpoint:
                seen += 1
                if seen == 1:
                    return b'{"total_count":0,"artifacts":[]}'
            return self.api(endpoint)

        with patch.dict(self.pages, status="in_progress", conclusion=None), patch("time.sleep") as sleep:
            handoff.fetch(self.dest, delayed)
            sleep.assert_called_once()
        self.assertEqual(seen, 2)

    def test_wrong_checkout_or_fork(self):
        with patch.dict(os.environ, GITHUB_SHA="f" * 40):
            self.reject()
        self.pr["head"]["repo"] = {"id": 23, "full_name": "foreign/example"}
        Path(os.environ["GITHUB_EVENT_PATH"]).write_text(json.dumps({"pull_request": self.pr}))
        self.reject()

    def test_wrong_workflow_or_attempt(self):
        with patch.dict(self.pages, path=".github/workflows/other.yml"):
            self.reject()
        with patch.dict(self.meta[101], name="candidate-pages-25-2"):
            self.reject()
        for key, value in [("id", 404), ("head_repository_id", 22), ("head_sha", "f" * 40)]:
            with patch.dict(self.meta[100]["workflow_run"], {key: value}):
                self.reject()
        for change in [dict(expired=True), dict(created_at="2020-01-01T00:00:00Z")]:
            for key in self.meta:
                with patch.dict(self.meta[key], change), self.assertRaises(handoff.Unavailable):
                    handoff.fetch(self.dest, self.api)
        with patch.dict(os.environ, CI_DIGEST="1" * 64):
            self.reject()
        self.zip[101] += b"changed"
        self.reject()

    def test_ambiguity_and_missing_pages_are_inconclusive(self):
        self.runs.append(dict(self.pages, id=26))
        with self.assertRaises(handoff.Unavailable):
            handoff.fetch(self.dest, self.api)
        self.runs.pop()
        for key, value in [("conclusion", "failure"), ("pull_requests", []), ("status", "queued")]:
            with patch.dict(self.pages, {key: value}), patch("time.sleep"), self.assertRaises(handoff.Unavailable):
                handoff.fetch(self.dest, self.api)
        self.runs.clear()
        with patch("time.sleep"), self.assertRaises(handoff.Unavailable):
            handoff.fetch(self.dest, self.api)
        self.assertFalse(self.dest.exists())

    def test_invalid_zip_member_or_malformed_json_even_when_digest_matches(self):
        with zipfile.ZipFile(io.BytesIO(self.zip[101])) as src:
            valid = src.read("live.json")
        link = zipfile.ZipInfo("live.json")
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        for data in [
            archive(link, valid),
            archive("../live.json", valid),
            archive("live.json", valid, extra=True),
            archive("live.json", b"x" * 1024 * 1024),
            archive("live.json", b'{"x":1,"x":2}'),
            archive("live.json", valid.replace(br'[\"sample\"]', b'[NaN]')),
            archive("live.json", valid.replace(b'"pages"', b'"ci"')),
        ]:
            self.store(101, data)
            self.reject()


if __name__ == "__main__":
    unittest.main()
