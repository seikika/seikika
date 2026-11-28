# Selecting the next generated skills

*Status:* File-size rehearsal verified. Other candidates await team pilots.
Start with the file-size package as a worked example for independent package authors and operators. Pilot pattern-count with one real deprecation next. Trial Storybook and pnpm/Expo only with teams that can run the corresponding build or install in their normal editing environment. Leave live service state and scheduled scan decisions in the operational portal.

The previous study established that compiled skills can deliver owner guidance. In its 12 sessions, one writer correctly reported a defective schema while leaving the functional requirement unresolved. Adding an executable negative example helped both the guide and skill arms reach the intended result. A new candidate therefore needs evidence of an editing problem and an independent check a consumer can actually perform. [Transfer trials](../../experiments/standard-skills/README.md)

| Package | Decision and reason | Behavior to verify before broader adoption |
|---|---|---|
| File-size | Provide the first end-to-end example. It works offline on one saved file, supports consumer-specific parameters and produces precise excess-line evidence. | A refactor preserves the public function's result. Splitting files alone cannot show that review became easier. |
| Pattern-count | Pilot one deprecation where the old spelling is easy to find and the replacement has a known consumer. | The migrated call still works. A fixture should include a legitimate match or a public interface that cannot yet be renamed. |
| Storybook | Offer a trial to a component-library team with an existing Storybook build. Check the saved configuration locally. | Build the story and exercise it. Having an accessibility addon configured does not establish that the rendered component is accessible. |
| pnpm/Expo | Trial with a team that owns a representative monorepo and a pinned package manager. | Verify workspace membership, a frozen install and resolution from the app. A nearby lockfile or compatible-looking version string can mislead. |
| Service catalog | Consider editing guidance for local declarations. Defer claims about deployed resources until the operator has current provider data. | Check that the deployed service belongs to the declared owner and environment using the authoritative provider. |
| OpenSSF Scorecard and SRE | Retain their reports as the verification route. A generated skill could route someone to the operator or a recent scan if repeated confusion justifies one. | Verify scan freshness, access and environment-specific evidence. A saved local edit cannot demonstrate a changed remote result. |

## Evidence for the selection

The CLI ran the existing package fixture suites from the source checkout. File-size and pattern-count passed four expectations each, Storybook two, pnpm/Expo four, service-catalog two, OpenSSF four and SRE six. Fixture counts describe the current suite. They do not measure agent demand or establish live deployment behavior.

The file-size rehearsal used separate temporary publisher and consumer directories. The author tested the package; the operator vendored it, chose a local scorecard name and limit, and compiled its guide with the installed CLI. The consumer caught an over-limit file, a wrong answer at a passing line count and stale generated instructions after edits from either role. The compiler now includes the resolved scorecard description so agents can read the configured limit before editing. [Run the rehearsal](../../examples/standard-skill-consumer/README.md)

## Repeat the decision in another organization

Record the affected role, standard revision, editing task and one recent instance of friction. Ask the package author for one valid case and one near miss. Ask the operator for the consumer test, scoped portal and intended discovery location. Have agents attempt the same task with the existing route and the proposed skill. Count correct artifacts, missed defects, legitimate rejections and unresolved concerns separately. Record check latency and any unavailable evidence. Expand when the pilot addresses the team's observed problem; keep the guide or portal workflow when it already serves the task. [Operator and author procedure](../../npm/site/src/content/docs/operators/compiled-skills.md)

## Sources

- [Standard skills study and preserved agent outcomes](../../experiments/standard-skills/README.md)
- [Seikika package catalog and publisher contracts](../../packages/README.md)
- [File-size package and its consumer-configured scope](../../packages/file-size/README.md)
- [OpenSSF Scorecard check definitions](https://github.com/ossf/scorecard/blob/main/docs/checks.md)
