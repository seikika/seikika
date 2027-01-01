# seikika-connector-assessments

This connector reads a portal's assessment files, the judgements people and agents record
against its rubrics, and reports one `assessment` record per entity and rubric and one `finding`
per failed or unsure verdict. With the portal manifest, it checks each file against the rubric it
names and reports whether the review covers the rubric's current version. It was part of
`seikika-connector-workspace` until
[workspace-debundling.md](../../docs/design/workspace-debundling.md) moved it here.

Use the connector binary from the same release as your Seikika CLI. If you build from source, build both from the same checkout.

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
