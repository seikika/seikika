"""Check that malformed or partial native results cannot become positive coverage."""
import json
from pathlib import Path
import sys
import shlex
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from super_linter_receipt import collect, subject


def result(target, code=0, stdout=""):
    command = "bash-exec " + shlex.quote(target) + (" true" if "being ignored" in stdout else "")
    return {"Command": command, "V": [target], "Exitval": code, "Signal": 0, "Stdout": stdout, "Stderr": ""}


class SuperLinterReceipt(unittest.TestCase):
    def test_engine_outcomes(self):
        path = "/tmp/lint/test with spaces.sh"
        for code, output, state in [
            (0, "", "evaluated"),
            (0, path + " is being ignored because IGNORE_LIBRARY is set to true\n", "skipped"),
            (1, f"Error: File:[{path}] is not executable\n", "findings"),
        ]:
            item = subject(result(path, code, output), "/tmp/lint")
            self.assertEqual((item["path"], item["state"]), ("test with spaces.sh", state))

    def test_ambiguous_workers(self):
        row = result("/tmp/lint/test.sh")
        for patch in ({"V": ["/elsewhere"]}, {"V": ["/tmp/lint/../x"]}, {"V": ["a", "b"]},
                      {"Command": "true"}, {"Signal": 9}, {"Exitval": True}, {"Stderr": "failure"}, {"Stdout": "unknown"}):
            with self.subTest(patch=patch), self.assertRaises(ValueError):
                subject(row | patch, "/tmp/lint")

    def test_roster_completion_and_revision(self):
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            arrays = directory / "super-linter-file-arrays"
            arrays.mkdir()
            roster = arrays / "file-array-BASH_EXEC"
            code = directory / "super-linter-parallel-command-exit-code-BASH_EXEC"
            rows = directory / "super-linter-worker-results-BASH_EXEC.json"
            path = "/src/test.sh"
            worker = json.dumps(result(path)) + "\n"
            def read(revision="a" * 40):
                return collect(directory, "/src", revision, "ops", "executable", "explicit")
            roster.write_text(path + "\n")
            rows.write_text(worker)
            with self.assertRaises(FileNotFoundError):
                read()
            code.write_text("0\n")
            baseline = read()
            self.assertEqual(baseline["revision"], "a" * 40)
            self.assertEqual(baseline, read())
            for file, bad in [(rows, worker * 2), (roster, path + "\n/src/omitted.sh\n"), (code, "1")]:
                original = file.read_text()
                file.write_text(bad)
                with self.subTest(file=file.name), self.assertRaises(ValueError):
                    read()
                file.write_text(original)
            with self.assertRaises(ValueError):
                read("HEAD")


if __name__ == "__main__":
    unittest.main()
