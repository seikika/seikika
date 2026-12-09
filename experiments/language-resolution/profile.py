"""Profile keys shared by E3 and the resolver.

S4S's profile (E3, E4) uses only `registry.<L>.extensions` and `exclude[].files`. The Codex
profile (E6) needs the additions below; each is a no-op for a profile that doesn't use it, so
the S4S results are unchanged.

- `registry.<L>.filenames`: a portal language matched by file name.
- `registry.<L>.interpreters`: a portal language matched by its shebang's interpreter.
- `registry.<L>.overrides`: documents that the portal rebinds an extension Linguist already maps.
  The rebinding itself is the same assignment as for a new extension.
- `prefer.<ext>.language`: the tie-break for a file Linguist leaves ambiguous.
- `exclude[].except`: globs an exclusion leaves in, such as a vendored tree's own build files.
- `everyFile[].skip`: globs a repository-wide tool doesn't run on, as the tool's own config says.
  A glob matches the whole path or any one path segment, as codespell's `skip` does.
- `exclude[].linguist`: exclude files Linguist flags `vendored`, `generated` or `documentation`.
  E6 tried `vendored` and dropped it: Linguist's vendor list also matches `.github/` and
  `.vscode/`, which it leaves out of language statistics but which a portal maintains.
"""

from __future__ import annotations

from fnmatch import fnmatchcase
from pathlib import PurePosixPath

from linguist import Linguist, Result


def apply_registry(ling: Linguist, prof: dict) -> None:
    """Add the portal's languages to Linguist's, by extension and by file name."""
    for name, lang in (prof.get("registry") or {}).items():
        ling.languages[name] = lang
        for e in lang.get("extensions", []):
            ling.by_ext[e] = [name]
        for f in lang.get("filenames", []):
            ling.by_name[f] = [name]
        for i in lang.get("interpreters", []):
            ling.by_interp[i] = [name]


def prefer(r: Result, prof: dict) -> Result:
    """Settle an ambiguous file with the profile's per-extension tie-break, if it has one."""
    if r.language or not r.candidates:
        return r
    rule = (prof.get("prefer") or {}).get(PurePosixPath(r.path).suffix)
    if rule and rule["language"] in r.candidates:
        r.language, r.strategy = rule["language"], "prefer"
    return r


def exclusion(prof: dict, path: str, r: Result | None, match) -> dict | None:
    """The first `exclude` entry that matches the path's globs or the file's Linguist flags."""
    for e in prof.get("exclude", []):
        if e.get("except") and match(path, e["except"]):
            continue
        if e.get("files") and match(path, e["files"]):
            return e
        if r is not None and any(
            getattr(r, flag, False) for flag in e.get("linguist", [])
        ):
            return e
    return None


def every_file_tools(prof: dict, path: str) -> list[dict]:
    """The repository-wide tools that run on this path, after each tool's own skip list."""
    parts = path.split("/")
    return [
        t
        for t in prof.get("everyFile") or []
        if not any(
            fnmatchcase(path, g) or any(fnmatchcase(seg, g) for seg in parts)
            for g in t.get("skip", [])
        )
    ]
