"""Protocol errors and implementation disagreements must never count as agreement."""

import json
import subprocess
import sys
import unittest

import compare


class External(unittest.TestCase):
    def test_disagreement(self):
        case = dict(next(compare.defaults()), facts='{"n":1,"unused":false}')
        engine = [sys.executable, "-c", """
import json, sys
cases = json.load(open(sys.argv[1]))
assert all("expected" not in c for c in cases)
print(json.dumps(["fail"] * len(cases)))
"""]
        diff, = compare.compare([case], engine, True)["differences"]
        self.assertEqual(json.loads(diff["reduced"]["facts"]), {"n": 1})
        self.assertEqual(diff["reference"], "pass")
        self.assertEqual(diff["observed"], "fail")
        self.assertEqual(diff["case"], case)

    def test_incomplete(self):
        for output in ("[]", '["pass","pass"]', '["maybe"]', '{}'):
            with self.assertRaises(ValueError):
                compare.run([sys.executable, "-c", f"print({output!r})"], [{}])
        with self.assertRaises(subprocess.CalledProcessError):
            compare.run([sys.executable, "-c", "exit(1)"], [{}])
        with self.assertRaises(ValueError):
            compare.run([], [])
