# Seikika

[Install the CLI and matching connectors](https://seikika.com/start/install/).

After a production incident, your team agrees that every database migration needs a rollback plan.
For the first few weeks, reviewers remember to ask for one. Six months from now, how will you know
whether the team is still following that agreement? How much work would it take to find out?

Seikika is an open-source developer portal and command-line tool for engineering standards.
You can start in one repository. Save the results of your existing checks in Git and compare
the next pull request with that baseline.

In a shared portal, use the catalog to find the services you own and see how each one measures
up. Give developers and agents guidance for changes that need judgment. Offer a self-service
action for a task you can repeat, such as creating a service from an approved template.

Our first goal is to **turn professional judgment into executable knowledge**.
The [project charter](https://seikika.com/philosophy/) explains how we decide what to check
and how we test [the standards themselves](packages/meta-scoring/README.md).

[Try one testing standard in Python and Rust](https://seikika.com/start/openclausespec/) or
[read the standards handbook](https://seikika.com/standards/handbook.html).

For a single rule, start with an [OpenClauseSpec clause](openclausespec/README.md).
[Seikika Core](verification/README.md) verifies measurements locally and can
share the same clause and evidence with another team. The [portal example](integrations/portal/README.md)
turns each decision into a scorecard result. These components are available
from source while the format is in draft.

The [standards handbook](standards/README.md) adds local owners, worked examples and
evidence guidance to the internal clauses. Start with
`python3 -B verification/guide find PATH --brief` from this checkout.
Read a decision in Markdown or JSON, or open the offline handbook alongside
the exact checks and review questions from the maintainer portals.

## Get started

| If you want to | Start here |
| --- | --- |
| Adopt standards in one repository | [Audit a recent change](https://seikika.com/start/quickstart/#audit-your-repository) to choose a useful first check and record the starting evidence. |
| Review standards coverage in a checkout | Run `seikika tools coverage` to inventory file types and join a full score report to review missing evidence. [Guide and JSON contract](docs/design/standards-coverage.md) |
| See your own services in a portal | [Create a portal on your machine](https://seikika.com/start/your-services/) from the repositories you have checked out. |
| Move from Backstage | [Follow the migration guide](https://seikika.com/operators/migrate-from-backstage/), which runs both side by side. |
| See scorecards on real repositories | [View the public organization scorecards](https://seikika.com/demo/organization/), or browse [Seikika's portal over its own code](https://demo.seikika.com/). It has one service, and shows no teams, APIs or builds. |
| Practice running a check | Run `seikika init` to choose connectors and standards packages. [Follow the quickstart](https://seikika.com/start/quickstart/) to catch a broken link. |
| Practice with example data | [Explore a portal](https://seikika.com/start/portal/) to look up a service, see who owns it, and inspect its score. |
| Bring GitHub or other data into a portal | [Browse the connector directory](https://seikika.com/connectors/) for setup guides. |
| Find the right CLI and connector | [Install Seikika](https://seikika.com/start/install/) for release and source build options. |

See [versions and upgrades](https://seikika.com/start/versions/) for compatibility
and the [releases](https://github.com/seikika/seikika/releases) for available binaries.

## Use or extend Seikika

- **Portal operators** can [enforce standards in CI](https://seikika.com/operators/ci/)
  or [deploy a shared portal](https://seikika.com/operators/deploy/). To apply your organization's
  identity, [add a logo and brand color](https://seikika.com/operators/branding/).
- **Package authors** can [share standards and write connectors](https://seikika.com/authors/) or
  browse the [first-party standards packages](https://seikika.com/packages/).
- **Developers and agents** can [read the catalog and request actions](https://seikika.com/users/).
- **Maintainers** can [build and check a source checkout](https://seikika.com/start/run/).
  See the [contribution workflow](AGENTS.md), [workspace crates](crates/README.md),
  and [design and research index](docs/README.md).

## Project status

Seikika is before version 1.0, and a minor release can contain breaking changes. One person
maintains it, with coding agents. The catalog, scorecards, documentation, sign-in, permissions and
self-service actions work today, in the browser, the CLI, HTTP and MCP. Most integrations have been
tested against stand-ins and not yet against the vendor's own service. The
[evidence table](docs/design/integration-evidence.md) says which.

Seikika [scores this repository](https://seikika.com/report/) using its own standards.
The [developer experience benchmarks](.seikika/benchmarks/) record how agents fare
on open-source tasks with Seikika and other tools.

## Help and license

Start with [troubleshooting](https://seikika.com/start/troubleshooting/) or
[open an issue](https://github.com/seikika/seikika/issues) with your version and
reproduction steps. Seikika is available under the [MIT license](LICENSE-MIT).
