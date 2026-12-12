"""Byte-level errors and policy checks outside the text-based decision corpus."""
import unittest

from reference import ROOT, evaluate, load_clause, measure


class ReferenceChecks(unittest.TestCase):
    selection = (ROOT / "examples/selection.yaml").read_bytes()

    def test_invalid_encoding(self):
        facts = '{"deselected":0}'
        for raw in (b'# \xff\n' + self.selection, self.selection.decode().encode('utf-16')):
            self.assertEqual(evaluate(raw, facts.encode()), "invalid-clause")
        for raw in (b'{"deselected":0,"\xff":1}', facts.encode('utf-16')):
            self.assertEqual(evaluate(self.selection, raw), "unknown")

    def test_invalid_escapes(self):
        for name in (br'"\ud800"', br'"\U00110000"', br'"\UFFFFFFFF"'):
            self.assertEqual(evaluate(self.selection.replace(b"deselected:", name+b":"), None),
                             "invalid-clause")

    def test_unicode_separators_preserve_spelling(self):
        for ch in ("\x85", "\u2028", "\u2029"):
            with self.subTest(codepoint=ord(ch)):
                first = f"a{ch}b"
                two = self.selection.replace(b"deselected:", f"a·b: 0\n  {first}:".encode())
                self.assertEqual(load_clause(two)["require"], {"a·b": 0, first: 0})
                comment = self.selection + f"\n# Note{ch}  deselected: 1\n".encode()
                self.assertEqual(load_clause(comment), load_clause(self.selection))
                invalid = self.selection.replace(b"deselected:", f'"a\\{ch}42":'.encode())
                self.assertEqual(evaluate(invalid, None), "invalid-clause")

    def test_oversized_numbers(self):
        number = b"1" * 5000
        with self.assertRaises(ValueError):
            load_clause(self.selection.replace(b"deselected: 0", b"deselected: " + number))
        self.assertEqual(evaluate(self.selection, b'{"deselected":' + number + b'}'), "unknown")

    def test_isolated_failure_requires_complete_agreement_elsewhere(self):
        cases = [({"a": 0, "b": 0}, "fail"), ({"a": 0}, "fail"),
                 ({"a": 0, "b": True}, "fail"), ({"a": 1, "b": 0}, "pass")]
        rule = {"a": 1, "b": 1}
        counts, missing = measure(rule, cases)
        self.assertEqual(counts, dict(passes=0, unknowns=0, disagreements=1, untested=2))
        self.assertEqual(missing, ["a", "b"])
        cases.append(({"a": 0, "b": 1}, "fail"))
        self.assertEqual(measure(rule, cases)[1], ["b"])

    def test_empty_example_set(self):
        counts, missing = measure({"a": 1}, [])
        self.assertEqual(counts, dict(passes=0, unknowns=0, disagreements=0, untested=1))
        self.assertEqual(missing, ["a"])
