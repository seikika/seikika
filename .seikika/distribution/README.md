# Find a Seikika distribution and get started

Maintainers own this discovery standard for the Seikika CLI, libraries, connectors,
standards packages, automation and public installation channels. A reader arriving
from a registry should be able to try one relevant task and get back to the right
listing or source from the guide. This score measures that journey. It cannot establish
search rank, registry availability or whether the instructions work for every reader.

## How to earn gold

| Level | Evidence required in addition to previous levels | Repair |
| --- | --- | --- |
| Bronze | The distribution has the expected identity, source and channel metadata. | Set the homepage to the specific guide and preserve the repository URL. Use the channel conventions below. |
| Silver | A visible inline link in the README or skill instructions points to the applicable guide. Its built HTML declares that exact URL as canonical. | Fix the Markdown link and rebuild. A code example or a preview of a released package cannot pass. |
| Gold | The link names the reviewed first task. The guide's main content links to the exact registry listing, release or source. | Update the [task and destination](../../npm/site/src/data/distribution.json) together with the README. Confirm that the instructions explain the named task. |

For example, a reader of `seikika-connector-github` can start by importing repositories
and code owners. The [GitHub guide](https://seikika.com/connectors/github/) links back
to [the crate](https://crates.io/crates/seikika-connector-github). A link to the GitLab
crate fails even if it works. A GitHub icon in site navigation is insufficient.

The [collector](collect.py) inventories candidates separately from the guide map.
It rejects missing, duplicate and stale subjects. Cargo library targets use docs.rs
for API documentation. npm includes the monorepo directory. Python supplies project
URLs. The image has OCI source, homepage and documentation labels. Validate the
portable plugin and both marketplace manifests together. Actions, skills, Go and
Git packages use their native manifest identity and adjacent instructions. The
package guide links to the exact Stable Git tag. Only packages absent from the
published package inventory use the Next guide and the checkout commit instead.
Provide both task links before the first release. Once listed, a package must
pass on Stable even if the Next guide still works.
A connector follows the same rule with one difference: its README links to the
Stable guide from the start, because the registry shows that README only once the
connector is released.

GitHub Releases cover the binary
archives and generated shell and PowerShell installers. The changelog generator
includes the installation guide in the release notes.

The [site component](../../npm/site/src/components/GuideContent.astro) supplies
return links where the guide lacks its own. For an existing in-article link, keep
one useful link. When a new distribution family appears, add discovery and
metadata checks as well as the guide entry. Review task wording with someone
trying that package, especially after a rename, ownership change or channel move.
The mechanical check compares the reviewed label and URL. Editorial quality and
successful installation require separate review.

## Verify before publishing

Use the [site build prerequisites](../../npm/site/README.md) and the checkout's
Python 3.11+ environment with PyYAML. From the repository root, put the built
`seikika` and `seikika-connector-runner` on PATH. Build the site for the intended
release before checking. The site report is assembled before the guides exist,
so the [Pages workflow](../../.github/workflows/pages.yml) runs this focused
[portal](seikika.yaml) after the build and before upload.

```sh
pnpm docs:build
mise run check:distribution
seikika report .seikika/distribution --all
```

The [gate](verify.py) runs the [collector checks](test_collect.py) and
[scorecard fixtures](standards.test.yaml), then checks the exact live subject set.
A skipped connector, fixture report, missing subject or any level below gold
fails the gate. Rebuild after changes to the guide map or the site. The report
shows repair evidence. No registry credentials or outbound requests are needed
for scoring a built checkout.

On 2026-12-13 the Stable 0.11.0 build passed for 74 of 74 subjects. Cargo metadata
and package lists covered 36 crates. Local npm tarballs and Python wheel and
source archive checks confirmed the links. These are pre-publication observations.
After release, check the registry-rendered README and homepage and follow the
return link. Record blocked access separately from a broken destination.
