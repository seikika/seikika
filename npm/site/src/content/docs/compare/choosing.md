---
title: Questions to ask before you choose Seikika
description: Check maturity, support, size, cost and the way out before you move from Backstage.
---

Seikika is younger than Backstage and much less proven. This page answers the questions that a feature table leaves out. For features, see the [comparison with Backstage](/compare/backstage/).

## Is it finished?

| Question | Answer |
| --- | --- |
| Is there a version 1? | No. Version 1 is in development, and a minor release can contain breaking changes. The [release notes](/start/versions/) mark them |
| How old is it? | The first release was on November 21, 2026. Backstage has been open source since 2020 |
| Which versions get security fixes? | The latest release only |
| Has an outside firm audited its security? | No. The [security page](/operators/security/) lists what protects a portal, so your own team can review it |
| What is the license? | MIT for Seikika's own code. A few files copied from other projects keep their own license, which is beside them |
| Who maintains it? | One person, who works with coding agents. Your company can fork it under the license |
| Can I buy support? | No. There is no paid support and no paid edition |
| Where do I get help? | [GitHub Issues](https://github.com/seikika/seikika/issues). No response time is promised, except for [security reports](/operators/security/#updates-and-vulnerability-reports) |

If your company needs a vendor, a large community or a long record in production behind its portal, choose Backstage or a commercial product.

## How large a catalog has been tested?

The largest catalog we served in a test had 10,000 components, on one machine with 4 CPUs. Release 0.17.0 used 183 MB of memory under load there, including OpenFGA and without Postgres. Backstage 1.58.0 used 790 MB in the same test. [Method and results](https://github.com/seikika/seikika/blob/main/experiments/backstage-compare/RESULTS.md)

Each instance holds the whole catalog in memory. The first read after a catalog change is slower than later ones, so a catalog that changes all the time needs more headroom than one with many readers. No test ran on separate hosts or with real users. Test with your own catalog.

## What does it take to run?

We do not know how many people it takes, because we have not measured it.

Some work is different from Backstage. You do not build an application unless you [add your own components](/authors/portal-components/). Configuration is text that you review, and an upgrade is a new image.

Other work stays the same. You run a service with Postgres, connect your identity provider, keep credentials for each tool, and help teams keep their catalog files right. Plan a pilot with one team and record the hours.

## Has every integration been used with the real service?

No. Most were tested only against stand-ins or other people's software, not the vendor's own service. The [table of evidence](https://github.com/seikika/seikika/blob/main/docs/design/integration-evidence.md) says which. Try the ones you depend on early in your pilot.

## What about our own plugins?

Seikika loads no Backstage plugins. [Decide what to build for each one](/operators/move-plugins/).

## Can we leave again?

If your catalog is `catalog-info.yaml` files, Seikika never changes them, and Backstage can read the same files. The [Backstage API](/connectors/backstage/surface/) also serves the whole catalog as Backstage entities.

The manifest, scorecards, actions, and the connectors, surfaces and components you wrote are made for Seikika. You would write them again. The permission model is a standard OpenFGA file. You also lose run records and values that people changed in the portal, unless you export them from Postgres.
