# Publishing a first-party connector

*Status: Implemented for the eight first-party connectors on November 29, 2026 (D01M8MR8YV1EDA3ZQFYR28EC796).*
A reader should be able to choose a connector, explain which portal decision it supports, and reproduce the evidence for that decision. This standard covers how the box presents its tools in Conduit, the public connector directory. The operator configures the source. The user reads a result or acts on it. The maintainer demonstrates both jobs on the current source track.

## Publication standard

Review each row independently for **every shipped connector**. A pass needs an inspectable receipt. A missing prerequisite, a contradicted default or a screenshot that shows a different outcome leaves the guide open for revision. No aggregate score can hide a failed row.

| Reader question | Passing evidence | Review method |
|---|---|---|
| Would I use this for my problem? | The directory card and overview name an actual decision. The first paragraph gives the circumstances and the person affected. | Try substituting the name of another connector. Rewrite a pitch that would still describe it equally well. |
| Which part does Seikika supply? | A diagram traces a named input through a record or mapping to a named surface. A capability list identifies the joins, scorecards or access policy needed for the result. | Follow the arrows into the example manifest. A connector that only acquires data cannot claim to decide ownership, grant access or deploy a Worker by itself. |
| Does it fit my deployment? | The profile names the Seikika track, run location, upstream protocol or edition, record kinds and update semantics. It links to the relevant technology. | Read the binary’s registration and configuration. State the supported interface. Claim a tested upstream version only with a version-specific receipt. |
| Can I set it up? | The reference covers every supported connector setting, nested keys, accepted shape, defaults or conditional requirements, credentials, a configuration example and a likely failure. | Compare the table with parsing code, including environment fallbacks, alternative credentials and conditional modes. Check a representative manifest. |
| What would I see? | The listing has a recognizable mark. A real screenshot shows the result, with a text equivalent and the fixture context. | Open the screenshot full size, read the deciding field, and reproduce it from the linked source. Use an original connector pictogram for an unbranded utility or protocol. |
| What should I do with it? | A separate example describes the operator’s choice, user interaction, expected observation and next action. | Run the printed command from its specified starting directory. Find the named entity and verify both the expected evidence and its interpretation. |
| Can I find and navigate it? | Directory, overview, reference and example form a linked path. Each guide is reachable from the sidebar and works at a narrow viewport. | Compare the rendered directory with the shipped crate inventory. Follow the journey by keyboard. Check image loading, table readability and page width. |

## Authoring a guide

1. Pick a specific decision in a fixture portal. Write down the source record, the mapping that matters and the field a reader should inspect. If the connector is thin, show the one field that changes the decision.
2. Add the profile to [the connector catalog data](../../npm/site/src/data/connectors.ts). Provide upstream links, exact record kinds and compatibility evidence. Add a local mark under [marks](../../npm/site/public/connectors/marks/). The named product or protocol must also appear in text.
3. Give the connector an overview, a reference and a worked example under [the public directory](../../npm/site/src/content/docs/connectors/). Use the shared overview component, preserve the connector’s existing URL, and keep commands and settings on their respective pages. Include the common manifest reference for settings shared by all connectors.
4. Use a real report or portal showing fixture data. Add the entity, fixture portal and target section to [the capture script](../../npm/report-ui/scripts/connector-captures.mjs). From the repository root, build the UI and CLI, then run `node npm/report-ui/scripts/connector-captures.mjs` with Playwright Chromium installed. `PLAYWRIGHT_CHROMIUM_EXECUTABLE` selects a local Chromium binary. Review the image and caption together.
5. Run the docs build, existing site scorecard and the [browser journey](../../npm/report-ui/scripts/connector-guides.mjs) exercised by the Pages smoke test. Record the fixture command, observed result and test boundary in the review. A fixture replay establishes what the reader can inspect. Provider authentication and version certification require their own evidence.

## Sources

- [Marketplace research and connector-by-connector review](../audits/connector-product-marketing.md)
- [Public site writing standards](../../npm/site/src/content/docs/maintainers/writing.md)
- [Connector engineering scorecard](connector-standards.md)
- [Publishing decision](../decisions/D01M8MR8YV1EDA3ZQFYR28EC796.md)
