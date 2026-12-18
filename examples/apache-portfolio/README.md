# Apache project sample

This independent adoption test covers eight public repositories in the Apache GitHub organization.
It is a convenience sample across four language ecosystems. It cannot establish foundation-wide
health or imply endorsement. Only the primary repositories were selected. No group coverage,
maturity stage or LFX match is inferred.

From the checkout root, with the prerequisites in the [portfolio kit](../../packages/portfolio/README.md), run

```sh
python3 packages/portfolio/assemble.py examples/apache-portfolio --out /tmp/apache --test
```

Open `/tmp/apache/index.html`. Run `seikika report . --skip seikika,seikika-assessments,seikika-languages -o web --out /tmp/replayed-apache` from
`/tmp/apache/workspace` to compose the eight independent publications again. The [federation design](https://github.com/seikika/seikika/blob/main/docs/design/federation.md)
explains how to separate a producer from the portal. This profile ships data only.
A new operator can begin with `roster.json` and `portfolio.json`. Replace the input repositories
and labels before collection. The other JSON files are saved observations.

The sample uses the same public metadata and file inspection terms as the
[CNCF example](../cncf-portfolio/README.md). Permission review on 2026-12-15 covered public
GitHub and OpenSSF project facts and links. No project code is executed or redistributed.
