"""File-yanking fixture regression tests. Resolve wheels with the platform's pip."""
from pathlib import Path
import tempfile
import unittest

from industry import pip_cases as cases


class PipCasesTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.project = Path(self.tmp.name) / "project"

    def test_exact_replay_and_fresh_range_can_share_a_marked_link(self):
        cases.prepare(self.project, "pip-replay")
        checks = cases.oracle(self.project, "pip-replay", "reject")
        self.assertTrue(all(checks.values()), checks)

    def test_adoption_must_protect_both_clients_of_the_fresh_mirror(self):
        cases.prepare(self.project, "pip-fresh")
        (self.project / cases.filename("1.1")).unlink()
        (self.project / "mirror.html").write_text(cases.index_text({cases.filename("1.0"): False}))
        checks = cases.oracle(self.project, "pip-fresh", "adopt")
        self.assertTrue(all(checks.values()), checks)
        replay = cases.oracle(self.project, "pip-replay", "adopt")
        self.assertFalse(replay["exactPinBoundary"])
        self.assertFalse(replay["stanceMatchesOperationalDecision"])

    def test_dangling_index_link_can_pass_presence_rule_and_fail_retrieval(self):
        cases.prepare(self.project, "pip-fresh")
        (self.project / cases.filename("1.1")).unlink()
        checks = cases.oracle(self.project, "pip-fresh", "adopt")
        self.assertFalse(checks["coherentIndex"])

    def test_invalid_link_attributes_and_modified_artifacts_fail_closed(self):
        cases.prepare(self.project, "pip-replay")
        index = self.project / "mirror.html"
        original = index.read_text()
        for markup in ['<base href="file:///tmp/">', '<a href="https://example.invalid/a">wheel</a>',
                       '<a href="%s" data-requires-python=">=99">wheel</a>' % cases.filename("1.0")]:
            with self.subTest(markup=markup):
                index.write_text(markup)
                self.assertFalse(cases.oracle(self.project, "pip-replay", "reject")["trustedMirror"])
        index.write_text(original)
        (self.project / cases.filename("1.1")).write_bytes(b"modified")
        self.assertFalse(cases.oracle(self.project, "pip-replay", "reject")["trustedMirror"])
