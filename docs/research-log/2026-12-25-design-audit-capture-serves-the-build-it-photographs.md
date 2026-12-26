---
date: 2026-12-25
---

# Design-audit capture serves the build it photographs

`capture.cjs --dir BUILD` now serves the directory itself on a port the kernel
picks, so a server left from an earlier round can't answer for the new build
([#648](https://github.com/seikika/seikika/issues/648)). The checks ran on
Linux with Node 22, Playwright and axe-core from `npm/report-ui`.

| Input | Result |
| --- | --- |
| The web and HTML reports of a portal, with hash routes | Every route captured |
| A Storybook 11 build of `report-ui`, with `--stories` | 15 screenshots, byte-identical to a capture through `python3 -m http.server` |
| A Storybook build without `--stories` | Stops and asks for `--stories`. An earlier draft captured Storybook's own controls and exited 0 |
| `--stories` with a name no story has, alone or beside one that matches | Stops and names it. Tried on a small stand-in for a Storybook build |
| Paths and symlinks that lead outside the directory | 404 |

`metrics.json` goes to blind auditors, so it records no URL for a `--dir`
capture. An output directory such as `/tmp/audit/before` can still name the
round if its path is shared with them.

macOS, Windows and Node 24 were not tried.
