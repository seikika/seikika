"""Measure Click's default Linux suite using pytest events or its JUnit export."""
import contextlib
import json
import os
from pathlib import Path
import sys
import tempfile
import xml.etree.ElementTree as ET


def junit(path):
    # The exported summary has no deselected count. Never infer zero.
    suite = ET.parse(path).getroot().find("testsuite")
    cases = suite.findall("testcase")
    failures = int(suite.attrib["failures"]) + int(suite.attrib["errors"])
    skips = suite.findall("testcase/skipped")
    expected = sum(skip.get("type") == "pytest.xfail" for skip in skips)
    if len(cases) != int(suite.attrib["tests"]) or len(skips) != int(suite.attrib["skipped"]):
        raise ValueError("inconsistent JUnit summary")
    return {"passed": len(cases) - failures - len(skips), "failed": failures,
            "skipped": len(skips) - expected, "expected_failed": expected}


class Events:
    def pytest_terminal_summary(self, terminalreporter):
        stats = terminalreporter.stats
        if stats.get("xpassed") or stats.get("rerun"):
            raise ValueError("unsupported nonstandard outcomes")
        self.counts = {field: len(stats.get(category, ())) for field, category in (
            ("passed", "passed"), ("failed", "failed"), ("skipped", "skipped"),
            ("expected_failed", "xfailed"), ("deselected", "deselected"))}
        self.counts["failed"] += len(stats.get("error", ()))


if __name__ == "__main__":
    root = Path(os.environ["SEIKIKA_SUBJECT"]).resolve()
    os.chdir(root)
    os.environ["PYTEST_DISABLE_PLUGIN_AUTOLOAD"] = "1"
    os.environ.pop("PYTEST_ADDOPTS", None)
    # A test launches a fresh interpreter. It must see the same checkout.
    os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
    os.environ["PYTHONPATH"] = os.pathsep.join(filter(None, (str(root / "src"), os.environ.get("PYTHONPATH"))))
    sys.path.insert(0, str(root / "src"))
    import pytest
    import click
    if not Path(click.__file__).is_relative_to(root / "src"):
        raise RuntimeError("wrong Click checkout")
    events = Events()
    with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(sys.stderr):
        report = Path(tmp) / "report.xml"
        options = ["-q", "-rs", "-p", "no:cacheprovider"]
        if sys.argv[1] == "xml":
            options.append("--junit-xml=" + str(report))
        elif sys.argv[1] != "events":
            raise ValueError("choose xml or events")
        code = pytest.main(options, plugins=[events] if sys.argv[1] == "events" else [])
        if code not in (0, 1):
            raise RuntimeError(f"pytest could not measure suite ({code})")
        facts = junit(report) if sys.argv[1] == "xml" else events.counts
        if bool(code) != bool(facts["failed"]):
            raise RuntimeError("incomplete outcome accounting")
    print(json.dumps({"predicateType": "https://example.org/evidence/test-counts/v2",
                      "predicate": facts}))
