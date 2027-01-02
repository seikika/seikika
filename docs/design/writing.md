# Check prose for the person who will use it

*Status:* [Adopted](../decisions/D01MA2RFK8RV8SFNN168JWM9KF1.md) for the maintainer SDLC.
The maintainers own the writing rules and exceptions. Vale is the standalone tool.
Seikika carries its findings and compares each file with its baseline.

Read the sentence as someone about to act on it. For example, “open a pull request” asks a contributor to create one. If you want them to study an earlier review, say “read the comments on a recently merged pull request.” Both sentences can pass Vale.

Use the [editorial library](../../npm/site/src/content/docs/maintainers/writing.md#editorial-library) to choose an example that fits the reader’s task. Keep the decision, the evidence and the next step close together.

| Reader | Where the profile applies | What to write and verify |
| --- | --- | --- |
| Developer evaluating or using Seikika | Public site Markdown and MDX, root README and one component deep under actions, crates, examples, npm, packages and plugins | Give a starting state, an action, the observable result and recovery. Replace internal IDs in link labels with the decision they describe. Keep the link. Run changed examples from the stated starting state. |
| Maintainer deciding what to build or ship | Markdown in `docs/design/` and the README, release guide, plan, v1 spec, lifecycle guide and glossary in `docs/` | Distinguish shipped behavior from a proposal. Cite decisions and primary evidence. State what would change the conclusion. An ID is useful here. |
| Agent acting in a checkout | Root `AGENTS.md`, `CLAUDE.md` and plugin `SKILL.md` files | Give the trigger, working directory, command, stop condition and next action. Keep aliases short and regenerate compiled instructions from their source. |

The [configuration](../../.vale.ini) selects these paths. Historical decisions, research
logs, archived experiments, fixture READMEs and compiled agent guidance stay outside
this gate. Follow the [site guide](../../npm/site/src/content/docs/maintainers/writing.md)
for reader tasks, accessibility and example evidence. Keep the existing site, link,
skill and SDK checks.

## Check a draft

From the checkout root, install the pinned tools with `mise install`. The rules ship
in [this checkout](../../.vale/styles). There is no package sync or network step
during linting. Save the file, then run either command on its checkout-relative path.

```sh
mise run check:writing README.md
vale --no-global --config=.vale.ini README.md
```

Omit the path from the mise task for the whole tree. Each alert gives a location,
rule and repair. A link labeled “here” is an error because the label makes little
sense in a list of links. Use the destination, such as “Installation guide”.
Vale exits 1 on errors and 2 if the check could not run. Resolve both before review.

Warnings also count in the portal. For example, change “Simply install the plugin”
to “From the checkout root, install the plugin” and give the command. Preserve code
spans, command output and link targets. Front matter is outside the prose rules.
In MDX, check the rendered text inside components. Review the rendered page when
a component supplies words the linter cannot see.

Suggestions invite judgment. In a design, “the change clearly improves accuracy”
needs a measurement. In “label the fixture clearly”, the same word describes a goal.
For an instruction such as “restart if necessary”, give the condition that requires
a restart. If the condition is unknown, ask the owner before publishing a guess.

## Interpret the gate

CI runs the same tasks and compares Vale's JSON with the portal records for the
[enrolled paths](../../.seikika/coverage.json). The `maintainer-writing` scorecard
uses the [runner's SARIF parser](../../.seikika/standards/writing.yaml) and a
[Vale output template](../../.vale/styles/config/templates/sarif.tmpl).
Suggestions stay local.

Run the [self-report](../../.seikika/README.md) after building the CLI and connectors.

```sh
mise run report:self -- --skip runner,github-actions --baseline .seikika/results.json
```

New files must be clean. One more warning in a file fails even if another file
improves. The ratchet compares each rule ID and message and counts repeated occurrences.
A line move passes. Replacing a warning with a different message fails.
Identical messages in the same file are interchangeable. Review the actual alerts. After a repair, inspect the diff, rerun with
`--update` and commit the smaller baseline. Never accept a regression to clear CI.

A green result can still leave a reader stranded. A command that requires an
undocumented token can pass every rule. Have a reader try the procedure with the
stated permissions. Record the first blocked step or the observed result and
version. Leave comprehension open if nobody tried it.

## Change a rule

Bring a disputed alert to the maintainers with its path, rule, passage and intended
meaning. Keep the smallest reproducer and a healthy control in the rule's tests.
Narrow the pattern or scope when the distinction is reliable. Keep ambiguous cases
advisory. CI rejects inline Vale directives so exceptions stay visible in the configuration. Run `mise run test:writing`,
lint the tree and review the affected files before changing a gate. Revisit the
profiles on a path move, a Vale upgrade or a missed defect.

## Sources

- [Adopter research, trials and permission review](../research-log/2026-12-17-vale-writing-profiles.md)
- [Vale configuration](https://docs.vale.sh/topics/.vale.ini), [scopes](https://docs.vale.sh/topics/scopes) and [rule tests](https://docs.vale.sh/topics/testing)
- [Original site writing decision](../decisions/D01M99YZSS9ZJTVZBBAVVTZEQ1J.md)
