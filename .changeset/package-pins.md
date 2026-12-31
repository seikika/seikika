---
"seikika": minor
---

`seikika.lock` pins packages in a new format

- A package pin now starts with `v2:sha256:` and covers each file's name and content separately. The old format let someone who serves a package, such as a mirror, rearrange its files without changing the pin.
- **Renew your pins:** upgrade the CLI everywhere, run `seikika install` once without `--frozen`, and commit `seikika.lock`. Old pins still work and print a warning. A later release will refuse them with `--frozen`.
- `seikika doctor` lists packages that still have an old pin.
- A package that holds symbolic links, or file names that some systems cannot store, can no longer be pinned.
- Git no longer converts line endings in a package. If you pinned one on Windows and `install` now reports a mismatch, delete its entry from `seikika.lock` and its cache directory, and install again.
- A `seikika.lock` in a format that this version does not know is an error.
