---
date: 2026-12-25
---

# Yamark write restores files whose content changed

`scripts/check-yaml.py --write` now parses each file Yamark rewrote, before
and after. It restores a file whose content differs, names the first
difference and exits 4
([#664](https://github.com/seikika/seikika/issues/664)). Yamark 0.6.1 exits 0
in both cases below, and `--check` accepts its damaged output for the first.

| Input | Yamark 0.6.1 writes | Repair |
| --- | --- | --- |
| `glob: {type: string, description: The entry's path glob.}` ([first seen 2026-11-23](2026-11-23-yamark-0-6-1-changes-a-flow-mapping-with-an-apostrophe.md)) | `glob: {type: "string, description: The entry's path glob.}"}` | Quote the description |
| A second document written `--- {apiVersion: v1, …}`, too wide for one line | `--- apiVersion: v1` followed by the other keys, which does not parse | Write that document in block style |

## Which differences count

I rewrote the tracked YAML with PyYAML in block and in flow layout (2,548
copies in a scratch directory), ran `yamark format` on them and compared the
parsed scalars. PyYAML's YAML 1.1 rules reported 61 changed files. YAML 1.2
core rules reported 15. The files I inspected from the difference were
timestamps whose quotes Yamark had dropped, which Seikika reads as strings
either way. Yamark also writes `"on"` as `on`. Under the 1.1 rules an author
could satisfy either the formatter or the comparison, but not both, so the
script compares under the 1.2 rules.

One of the 15 was `null` written for an empty value. The script treats the
spellings of null as equal. The others I inspected were the two defects above.

PyYAML's pure Python parser rejected seven valid tracked files, so the
comparison requires libyaml, which PyYAML's wheels include.

## Limits

The comparison covers parsed content: types, values, keys, order and
documents. It does not notice a lost comment. I have not reported either
defect to Yamark.
