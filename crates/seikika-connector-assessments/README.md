# seikika-connector-assessments

A tool in the box that reads a portal's assessment files, the judgements people and agents record
against its rubrics, and reports one `assessment` record per entity and rubric and one `finding`
per failed or unsure verdict. With the portal manifest, it checks each file against the rubric it
names and reports whether the review covers the rubric's current version. It was part of
`seikika-connector-workspace` until
[workspace-debundling.md](../../docs/design/workspace-debundling.md) moved it here.

This connector brings data from its source into a Seikika portal. Use the binary
with the matching Seikika release or build both from the same source checkout.

## Use the connector

The core declares it in every portal as the reserved `seikika-assessments` connector, reading
`assessments/` next to the manifest and each `portal.assessmentDirectories` entry, so install it
next to `seikika`. It reads files only and never uses the network.

| Key | Meaning |
| --- | --- |
| `root` | The directory the globs and each `path` start at. Default `.`. Quotes and citations start at the root of the Git checkout that holds the portal |
| `exclude` | Globs never read |
| `assessments` | Globs of assessment files. Without one, it reports nothing |
| `assessmentManifest` | The portal manifest, to check each file against the portal's rubrics |

```sh
seikika connector records --portal . --name seikika-assessments
```

- [Install Seikika and connectors](https://seikika.com/start/install/)
- [Load a recorded assessment into a scorecard](https://seikika.com/connectors/assessments/)
- [Connector source and tests](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-assessments/src)
