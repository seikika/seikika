"""A Linguist-order file classifier: the prototype for experiment E1.

It reads GitHub Linguist's own rule files (`languages.yml`, `heuristics.yml`, `vendor.yml`,
`documentation.yml`) from a directory given on the command line, pinned by the README to a
Linguist release, and applies Linguist's strategies in Linguist's order:

    override (.gitattributes) > modeline > filename > shebang > extension > heuristics

It stops there. Linguist's last strategy, a naive Bayes classifier, is left out on purpose: a
file still ambiguous after the heuristics is reported as ambiguous, with its candidates.
Ruby regular expressions are translated to Python's dialect where they differ (see `ruby_re`).
"""

from __future__ import annotations

import re
import subprocess
from dataclasses import dataclass, field
from pathlib import Path

import yaml

ATTRS = (
    "linguist-language",
    "linguist-generated",
    "linguist-vendored",
    "linguist-documentation",
    "linguist-detectable",
)
MODELINE = [
    re.compile(r"-\*-(?:\s*(?:mode:\s*)?)([\w+#.-]+)(?:\s*;.*?)?\s*-\*-", re.I),
    re.compile(
        r"(?:vim?|ex)(?:[<=>]?\d+)?:.*?\b(?:ft|filetype|syntax)\s*=\s*([\w+#.-]+)", re.I
    ),
]


def ruby_re(pattern: str) -> re.Pattern:
    """Compile a Ruby regular expression as Python would need it.

    Ruby's `^` and `$` match at every line, `(?m)` is Python's `(?s)`, `\\z` is `\\Z`, `\\h` is a
    hex digit, and named groups lack Python's `P`.
    """
    p = pattern.replace(r"\z", r"\Z").replace(r"\h", "[0-9a-fA-F]")
    p = re.sub(r"\(\?<([A-Za-z_]\w*)>", r"(?P<\1>", p)
    p = re.sub(r"\\k<([A-Za-z_]\w*)>", r"(?P=\1)", p)
    p = p.replace("(?m)", "(?s)").replace("(?m:", "(?s:")
    return re.compile(p, re.M)


@dataclass
class Result:
    path: str
    language: str | None
    strategy: str | None
    candidates: list[str] = field(default_factory=list)
    generated: bool = False
    vendored: bool = False
    documentation: bool = False
    detectable: bool | None = None
    binary: bool = False


class Linguist:
    def __init__(self, rules: Path):
        self.languages = yaml.safe_load((rules / "languages.yml").read_text())
        self.by_ext: dict[str, list[str]] = {}
        self.by_name: dict[str, list[str]] = {}
        self.by_interp: dict[str, list[str]] = {}
        self.by_alias: dict[str, str] = {}
        for name, lang in self.languages.items():
            self.by_alias[name.lower()] = name
            for a in lang.get("aliases") or []:
                self.by_alias[a.lower()] = name
            for e in lang.get("extensions") or []:
                self.by_ext.setdefault(e.lower(), []).append(name)
            for f in lang.get("filenames") or []:
                self.by_name.setdefault(f, []).append(name)
            for i in lang.get("interpreters") or []:
                self.by_interp.setdefault(i, []).append(name)
        h = yaml.safe_load((rules / "heuristics.yml").read_text())
        self.named = h.get("named_patterns", {})
        self.heuristics = h["disambiguations"]
        self.bad_patterns = 0
        self.vendor = self._regexes(rules / "vendor.yml")
        self.documentation = self._regexes(rules / "documentation.yml")

    def _regexes(self, path: Path) -> list[re.Pattern]:
        out = []
        for p in yaml.safe_load(path.read_text()):
            try:
                out.append(ruby_re(p))
            except re.error:
                self.bad_patterns += 1
        return out

    def type_of(self, language: str) -> str | None:
        return self.languages.get(language, {}).get("type")

    def group_of(self, language: str) -> str:
        return self.languages.get(language, {}).get("group") or language

    # --- strategies -------------------------------------------------------------------------

    @staticmethod
    def extensions(name: str) -> list[str]:
        """Linguist's `FileBlob#extensions`: `a.d.ts` gives `.d.ts` then `.ts`."""
        _, *segments = name.lower().split(".")
        return ["." + ".".join(segments[i:]) for i in range(len(segments))]

    def by_extension(self, name: str) -> list[str]:
        for e in self.extensions(name):
            if e in self.by_ext:
                return self.by_ext[e]
        return []

    def shebang(self, data: str) -> list[str]:
        if not data.startswith("#!"):
            return []
        words = data.split("\n", 1)[0][2:].strip().split()
        if not words:
            return []
        script = words[0].rsplit("/", 1)[-1]
        if script == "env":
            rest = [w for w in words[1:] if not w.startswith("-") and "=" not in w]
            if not rest:
                return []
            script = rest[0].rsplit("/", 1)[-1]
        script = re.sub(r"(\.\d+)$", "", script)
        return self.by_interp.get(script, [])

    def modeline(self, data: str) -> list[str]:
        lines = data.split("\n")
        window = "\n".join(lines[:5] + lines[-5:])
        for rx in MODELINE:
            m = rx.search(window)
            if m and m.group(1).lower() in self.by_alias:
                return [self.by_alias[m.group(1).lower()]]
        return []

    def _rule_matches(self, rule: dict, data: str) -> bool:
        if "and" in rule:
            return all(self._rule_matches(r, data) for r in rule["and"])
        ok = True
        for key, negate in (
            ("pattern", False),
            ("named_pattern", False),
            ("negative_pattern", True),
        ):
            if key not in rule:
                continue
            pats = self.named[rule[key]] if key == "named_pattern" else rule[key]
            pats = pats if isinstance(pats, list) else [pats]
            try:
                hit = any(ruby_re(p).search(data) for p in pats)
            except re.error:
                self.bad_patterns += 1
                return False
            ok = ok and (not hit if negate else hit)
        return ok

    def heuristic(self, name: str, data: str, candidates: list[str]) -> list[str]:
        exts = self.extensions(name)
        for d in self.heuristics:
            if not set(d.get("extensions", [])) & set(exts):
                continue
            for rule in d["rules"]:
                if self._rule_matches(rule, data):
                    langs = rule["language"]
                    langs = langs if isinstance(langs, list) else [langs]
                    picked = (
                        [x for x in langs if x in candidates] if candidates else langs
                    )
                    return picked
            return []
        return []

    # --- the whole thing --------------------------------------------------------------------

    def classify(self, root: Path, path: str, attrs: dict[str, str]) -> Result:
        full = root / path
        r = Result(path, None, None)
        r.vendored = flag(attrs.get("linguist-vendored")) or any(
            rx.search(path) for rx in self.vendor
        )
        r.documentation = flag(attrs.get("linguist-documentation")) or any(
            rx.search(path) for rx in self.documentation
        )
        r.generated = flag(attrs.get("linguist-generated"))
        det = attrs.get("linguist-detectable", "unspecified")
        r.detectable = None if det == "unspecified" else flag(det)
        override = attrs.get("linguist-language", "unspecified")
        if override not in ("unspecified", "set", "unset"):
            r.language, r.strategy = self.by_alias.get(override.lower()), "override"
            return r
        try:
            raw = full.read_bytes()
        except OSError:
            return r
        if b"\0" in raw[:8000]:
            r.binary = True
            return r
        data = raw.decode("utf-8", errors="replace")
        name = full.name
        candidates: list[str] = []
        for strategy, found in (
            ("modeline", lambda: self.modeline(data)),
            ("filename", lambda: self.by_name.get(name, [])),
            ("shebang", lambda: self.shebang(data)),
            ("extension", lambda: self.by_extension(name)),
            ("heuristics", lambda: self.heuristic(name, data, candidates)),
        ):
            got = found()
            if candidates and strategy != "heuristics":
                got = [x for x in got if x in candidates] or []
            if len(got) == 1:
                r.language, r.strategy = got[0], strategy
                return r
            if len(got) > 1:
                candidates = got
        if len(candidates) > 1:
            r.strategy, r.candidates = "ambiguous", sorted(candidates)
        return r

    def counted(self, r: Result) -> bool:
        """Whether GitHub's language bar would count the file (Linguist's `include_in_language_stats?`)."""
        if (
            r.language is None
            or r.binary
            or r.vendored
            or r.generated
            or r.documentation
        ):
            return False
        if r.detectable is not None:
            return r.detectable
        return self.type_of(r.language) in ("programming", "markup")


def flag(value: str | None) -> bool:
    return value not in (None, "unspecified", "unset", "false")


def tracked(root: Path) -> list[str]:
    out = subprocess.run(
        ["git", "-C", str(root), "ls-files", "-z"], capture_output=True, check=True
    )
    return [
        p
        for p in out.stdout.decode().split("\0")
        if p and (root / p).is_file() and not (root / p).is_symlink()
    ]


def attributes(root: Path, paths: list[str]) -> dict[str, dict[str, str]]:
    """`git check-attr` for the linguist attributes of every path, in one process."""
    proc = subprocess.run(
        ["git", "-C", str(root), "check-attr", "-z", "--stdin", *ATTRS],
        input="\0".join(paths).encode() + b"\0",
        capture_output=True,
        check=True,
    )
    fields = proc.stdout.decode().split("\0")
    out: dict[str, dict[str, str]] = {}
    for i in range(0, len(fields) - 2, 3):
        out.setdefault(fields[i], {})[fields[i + 1]] = fields[i + 2]
    return out
