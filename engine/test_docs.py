"""Follow navigation from each generated edition in a relocated, real compiled bundle."""
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from urllib.parse import unquote, urlsplit

from docs import prose_html

ROOT = Path(__file__).resolve().parents[1]


class HtmlNavigation(HTMLParser):
    def __init__(self, file):
        super().__init__()
        self.ids = []
        self.links = []
        self.feed(file.read_text())

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            self.ids.append(attrs["id"])
        if tag == "a" and "href" in attrs:
            self.links.append(attrs["href"])


def markdown_links(path):
    return re.findall(r"\[[^\]\n]*\]\(([^)\n]+)\)", path.read_text())


class RelocatedEditions(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.temp.cleanup)
        tmp = Path(cls.temp.name)
        original = tmp / "build"
        cls.bundle = tmp / "copied outputs Ω" / "editions"
        subprocess.run([sys.executable, str(ROOT / "engine/compile.py"),
                        str(ROOT / "examples/checksums"), str(ROOT / "examples/release"),
                        "--out", str(original)], check=True, capture_output=True)
        shutil.copytree(original, cls.bundle)
        shutil.rmtree(original)
        cls.html = cls.bundle / "standard.html"
        cls.navigation = HtmlNavigation(cls.html)
        cls.model = json.loads((cls.bundle / "standard.json").read_text())

    def resolve(self, page, url):
        loc = urlsplit(url)
        if loc.scheme in {"https", "http"}:
            return None
        self.assertFalse(loc.scheme or loc.netloc or loc.path.startswith("/"), url)
        file = (page.parent / unquote(loc.path)).resolve() if loc.path else page
        self.assertTrue(file.is_relative_to(self.bundle), url)
        self.assertTrue(file.is_file(), f"broken link in {page}: {url}")
        if loc.fragment:
            self.assertEqual(file, self.html)
            self.assertIn(unquote(loc.fragment), self.navigation.ids)
            self.assertIn("%23", loc.fragment, "canonical package#clause delimiter is encoded")
        return file, unquote(loc.fragment)

    def test_all_links_resolve_after_copy(self):
        self.assertCountEqual(self.navigation.ids, self.model["clauses"].keys())
        for page in (self.html, *self.bundle.rglob("*.md")):
            links = self.navigation.links if page == self.html else markdown_links(page)
            self.assertTrue(links, page)
            for url in links:
                with self.subTest(page=page.name, url=url):
                    self.resolve(page, url)
        skill = self.bundle / "SKILL.md"
        self.assertIn((self.bundle / "agent.md", ""), [self.resolve(skill, url) for url in markdown_links(skill)])
        mapping = json.loads((self.bundle / ".opencodereview/rule.json").read_text())
        self.assertTrue((self.bundle / mapping["rules"][0]["rule"]).is_file())

    def test_html_prose_examples_remain_literal(self):
        body = prose_html("Use `cargo clippy -p <crate> --all-targets`.\n\nThen run the command.\n"
                         "```sh\ncargo clippy -- -D warnings\n# literal <target>\n```\n\nRead the output.")
        self.assertIn("<code>cargo clippy -p &lt;crate&gt; --all-targets</code>", body)
        self.assertIn("<p>Then run the command.</p><pre><code>", body)
        self.assertIn("cargo clippy -- -D warnings\n# literal &lt;target&gt;</code></pre>", body)
        self.assertTrue(body.endswith("<p>Read the output.</p>"))

    def test_origins_and_typed_links_are_actionable(self):
        for page in (self.html, self.bundle / "standard.md", self.bundle / "agent.md",
                     self.bundle / ".opencodereview/rules/standards.md"):
            body = page.read_text()
            links = self.navigation.links if page == self.html else markdown_links(page)
            targets = [self.resolve(page, url) for url in links]
            for key, clause in self.model["clauses"].items():
                origin = self.model["origins"][key]
                file = self.bundle / origin["file"]
                self.assertIn((file, ""), targets)
                self.assertIn(f"line {origin['line']} ({origin['pointer']})", body)
                self.assertIn("id: " + key.split("#")[1], file.read_text().splitlines()[origin["line"]-1])
                self.assertIn((self.html, key), targets)
                for relation, label in (("requires", "Prerequisites"), ("seeAlso", "Related clauses")):
                    for target in clause[relation]:
                        expected = target.replace("#", "%23")
                        self.assertRegex(body, re.escape(label) + r"[^\n]*standard\.html#" + re.escape(expected))


if __name__ == "__main__":
    unittest.main(verbosity=2)
