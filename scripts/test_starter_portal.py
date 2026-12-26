"""Check the portal `seikika init --yes` writes from a second checkout, with the built binaries.

`CleanCheckout` installs it from a clone with an empty cache and a frozen lockfile. It fetches the
published package the starter pins, so it needs GitHub.
`InheritedReviews` installs the meta-scoring package from the working tree and compares the reviews
the portal inherits with the scorecards and rubrics the package defines. The test in
crates/seikika-cli/tests/init.rs holds their number, so dropping a definition fails there.

    mise run test:starter-portal
"""

from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get("SEIKIKA_BIN_DIR", ROOT / "target/debug")).resolve()
PACKAGE = ROOT / "packages/meta-scoring"
SOURCE = "github:seikika/seikika/packages/meta-scoring@"
GUIDE = "https://github.com/seikika/seikika/blob/main/plugins/seikika-operator/skills/seikika/references/review.md"


# A hook exports GIT_DIR, which would send these commits to the developer's own repository. Their
# hooks, ignore rules and line endings would change what the tests see.
ENV = {
    k: v
    for k, v in os.environ.items()
    if not k.startswith(("SEIKIKA_", "GIT_CONFIG"))
    and k
    not in {
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_PREFIX",
        "GIT_NAMESPACE",
    }
} | {
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
    "SEIKIKA_CONNECTORS_DIR": str(BIN),
    "PATH": f"{BIN}{os.pathsep}{os.environ['PATH']}",
}


def git(folder, *args):
    identity = ["-c", "user.name=Test", "-c", "user.email=test@example.com"]
    done = subprocess.run(["git", "-C", folder, *identity, *args], env=ENV, capture_output=True, text=True, check=True)
    return done.stdout.strip()


def commit(folder):
    git(folder, "add", "-A")
    git(folder, "commit", "-q", "-m", "test")
    return git(folder, "rev-parse", "HEAD")


def pinned(checkout):
    """The meta-scoring reference in the starter's manifest."""
    manifest = yaml.safe_load((checkout / ".seikika/seikika.yaml").read_text())
    [include] = manifest["include"]
    return include["package"]


class Starter(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.temp = Path(folder.name)
        self.env = dict(ENV)

    def seikika(self, checkout, *args, cache="cache", code=0):
        """Run the CLI in `checkout`; `cache` names a package cache that starts empty."""
        env = self.env | {"SEIKIKA_CACHE_DIR": str(self.temp / cache)}
        done = subprocess.run([BIN / "seikika", *args], cwd=checkout, env=env, capture_output=True, text=True)
        self.assertEqual(done.returncode, code, f"seikika {' '.join(args)}\n{done.stdout}{done.stderr}")
        return done.stdout if code == 0 else done.stderr

    def starter(self):
        """A new repository with one Markdown page and the default portal."""
        checkout = self.temp / "starter"
        checkout.mkdir()
        git(checkout, "init", "-q")
        (checkout / "README.md").write_text("# Home\n")
        self.seikika(checkout, "init", "--yes")
        return checkout


class CleanCheckout(Starter):
    def test_a_second_contributor_reproduces_the_portal(self):
        starter = self.starter()
        self.seikika(starter, "install", ".seikika")
        commit(starter)
        self.assertIn(".seikika/seikika.lock", git(starter, "ls-files").splitlines())

        clone = self.temp / "clone"
        git(self.temp, "clone", "-q", starter, clone)
        files = [clone / ".seikika" / name for name in ("seikika.yaml", "seikika.lock")]
        before = [f.read_bytes() for f in files]
        installed = self.seikika(clone, "install", "--frozen", ".seikika", cache="second")
        self.assertIn(pinned(starter), installed)
        package = self.temp / "second/packages/seikika/seikika" / pinned(starter).removeprefix(SOURCE) / "packages/meta-scoring"
        self.assertTrue((package / "seikika-package.yaml").is_file(), package)
        self.assertEqual([f.read_bytes() for f in files], before)

        self.seikika(clone, "validate", ".seikika", cache="second")
        self.seikika(clone, "test", ".seikika", cache="second")
        report = json.loads(self.seikika(clone, "report", ".seikika", "-o", "json", cache="second"))
        self.assertEqual(report["skippedConnectors"], [])
        self.assertEqual(report["scores"]["docs"]["doc:README.md"]["rules"], {"links-resolve": "pass"})
        subjects = report["scores"]["meta-scorecard"]
        self.assertLessEqual({"scorecard:portal/docs", "scorecard:portal/meta-rule"}, subjects.keys())

        # Without the lockfile, neither an empty cache nor a filled one gets past --frozen.
        unlocked = self.temp / "unlocked"
        git(self.temp, "clone", "-q", starter, unlocked)
        (unlocked / ".seikika/seikika.lock").unlink()
        for cache in ("third", "second"):
            error = self.seikika(unlocked, "install", "--frozen", ".seikika", cache=cache, code=2)
            self.assertIn("not pinned in seikika.lock", error)
            self.assertIn("run seikika install without --frozen, then commit seikika.lock", error)
            self.assertFalse((unlocked / ".seikika/seikika.lock").exists())


class InheritedReviews(Starter):
    def setUp(self):
        super().setUp()
        self.checkout = self.starter()
        self.source = self.temp / "source"
        shutil.copytree(PACKAGE, self.source / "packages/meta-scoring")
        git(self.source, "init", "-q")
        # `seikika install` fetches seikika/seikika from here instead of GitHub.
        served = self.temp / "host/seikika/seikika.git"
        served.parent.mkdir(parents=True)
        served.symlink_to(self.source / ".git")
        self.env["SEIKIKA_GIT_URL"] = (self.temp / "host").as_uri()

    def expected(self):
        """The subject and rubric of every review the package owes, from its definitions alone."""
        pairs = []
        for fragment in sorted((PACKAGE / "fragments").glob("*.yaml")):
            defined = yaml.safe_load(fragment.read_text())
            for kind, section in (("scorecard", "scorecards"), ("rubric", "rubrics")):
                pairs += [(f"{kind}:portal/{d['name']}", f"{kind}-quality") for d in defined.get(section, [])]
        return pairs

    def listed(self):
        """Install the package as `self.source` has it now and list the portal's reviews."""
        file = self.source / "packages/meta-scoring/reviews.json"
        reviews = Counter(f"{r['kind']}:{r['name']}" for r in json.loads(file.read_text())["reviews"])
        self.assertEqual([name for name, count in reviews.items() if count > 1], [], "duplicate reviews in the package")
        manifest = self.checkout / ".seikika/seikika.yaml"
        manifest.write_text(manifest.read_text().replace(pinned(self.checkout), SOURCE + commit(self.source)))
        self.seikika(self.checkout, "install", ".seikika")
        bundle = hashlib.sha256(file.read_bytes()).hexdigest()
        rubrics = json.loads(self.seikika(self.checkout, "assess", "check", ".seikika", "-o", "json"))["rubrics"]
        rows = [((row["entity"], rubric), row) for rubric, found in rubrics.items() for row in found]
        return rows, f"package:{bundle}/reviews.json#"

    def problems(self):
        """How the reviews in the portal differ from the complete inherited set, by name."""
        rows, origin = self.listed()
        # The portal's own card and the portal itself wait for a local judgment.
        local = {("scorecard:portal/docs", "scorecard-quality"), ("portal:portal", "portal-quality")}
        expected = set(self.expected())
        found = Counter(pair for pair, _ in rows)
        problems = [f"missing {pair}" for pair in expected | local if pair not in found]
        problems += [f"unexpected {pair}" for pair in found if pair not in expected | local]
        problems += [f"duplicate {pair}" for pair, count in found.items() if count > 1]
        for pair, row in rows:
            review = {key: row.get(key) for key in ("state", "verdict", "packageReview")}
            wanted = {"state": "missing", "verdict": None, "packageReview": None}
            if pair in expected:
                kind, name = pair[0].split(":portal/")
                wanted = {"state": "fresh", "verdict": "pass", "packageReview": f"{origin}{kind.title()}:{name}"}
            if pair in expected | local and review != wanted:
                problems.append(f"{pair}: {review}, expected {wanted}")
        return sorted(problems)

    def test_the_portal_inherits_every_review_the_package_owes(self):
        self.assertEqual(self.problems(), [])

        # A definition that changes without a renewed review loses that review and no other.
        fragment = self.source / "packages/meta-scoring/fragments/assessments.yaml"
        original = fragment.read_text()
        self.assertEqual(original.count(GUIDE), 1)
        fragment.write_text(original.replace(GUIDE, "https://example.com/review.md"))
        [problem] = self.problems()
        self.assertIn("scorecard:portal/meta-assessment", problem)
        self.assertIn("'state': 'missing'", problem)

        fragment.write_text(original)
        self.assertEqual(self.problems(), [])


if __name__ == "__main__":
    unittest.main()
