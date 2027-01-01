---
title: Questions to ask before you choose Seikika
description: Find out whether Seikika suits you, try it with little risk, and check maturity, support, size and the way out.
---

Seikika is younger than Backstage and much less proven. This page answers the questions that a feature table leaves out. For features, see the [comparison with Backstage](/compare/backstage/).

## Who does Seikika suit?

Consider Seikika if one of these is your main need, and you can accept [its maturity](#is-it-finished):

| You want to | What Seikika gives you |
| --- | --- |
| Turn engineering standards into checks | [Scorecards](/operators/standards/) that show the evidence for each result and how to fix it. [Checks in CI](/operators/ci/) report new findings and let old ones wait. This works in one repository, without a portal |
| Add standards to the portal you have | Seikika [reads a Backstage catalog](/connectors/backstage/) and leaves it unchanged |
| Run a portal without building an application | One program or image, configured in files. You can check a change and [see its effect on the catalog and scores](/operators/portal/) before you deploy it |
| Keep integrations apart | Each connector is a separate process with its own credentials. [Its limits](/operators/security/) are listed. Backstage's plugins on one server [share a process](https://github.com/backstage/backstage/blob/master/docs/overview/threat-model.md) |
| Use a small server | About 217 MB of memory in [our test](#how-large-a-catalog-has-been-tested), and 795 MB for Backstage |

## How can we try it with little risk?

Start with a trial that you can throw away:

1. [Open your own services in a portal](/start/your-services/) on a laptop. You need no database or account. To undo it, delete the files it lists.
2. Or [audit one repository](/start/quickstart/#audit-your-repository) from the command line.
3. If you run Backstage, [read its catalog](/operators/migrate-from-backstage/) into a second portal. Backstage keeps working, and Seikika writes nothing to it.

Choose one question that your team has today, such as who owns a service. Stop if the trial does not answer it better than what you have.

## Is it finished?

| Question | Answer |
| --- | --- |
| Is there a version 1? | No. Version 1 is in development, and a minor release can contain breaking changes. The [release notes](/start/versions/) mark them |
| How old is it? | The first release was on November 21, 2026. Backstage has been open source since 2020 |
| Which versions get security fixes? | The latest release only |
| Has an outside firm audited its security? | No. The [security page](/operators/security/) lists what protects a portal, so your own team can review it |
| What is the license? | MIT for Seikika's own code. A few files copied from other projects keep their own license, which is beside them |
| Who maintains it? | One person, who works with coding agents |
| What if that person stops? | No one else has promised to continue. The license lets your company fork it, and your [catalog files stay yours](#can-we-leave-again) |
| Can I buy support? | No. There is no paid support and no paid edition |
| Where do I get help? | [GitHub Issues](https://github.com/seikika/seikika/issues). No response time is promised, except for [security reports](/operators/security/#updates-and-vulnerability-reports) |

If your company needs a vendor, a large community or a long record in production behind its portal, choose Backstage or a commercial product.

## How large a catalog has been tested?

The largest catalog in our comparison with Backstage had 10,000 components, on one machine with 4 CPUs. Release 0.20.0 used about 217 MB of memory under load there, without Postgres. Backstage 1.58.0 used about 795 MB in the same test. [Results](https://github.com/seikika/seikika/blob/main/experiments/backstage-compare/RESULTS.md)

Each instance holds the whole catalog in memory. The first read after a catalog change is slower than later ones, so a catalog that changes all the time needs more headroom than one with many readers. No test ran on separate hosts. Test with your own catalog.

## What does it take to run?

We do not know how many people it takes, because we have not measured it.

Some work is different from Backstage. You do not build an application. In release 0.23 and earlier, [your own components](/authors/portal-components/) are the exception. Configuration is text that you review, and an upgrade is a new image.

Other work stays the same. You run a service with Postgres, connect your identity provider, keep credentials for each tool, and help teams keep their catalog files right. Plan a pilot with one team and record the hours.

## Has every integration been used with the real service?

No. Most were tested only against stand-ins or other people's software, not the vendor's own service. The [table of evidence](https://github.com/seikika/seikika/blob/main/docs/design/integration-evidence.md) says which. Try the ones you depend on early in your pilot.

These are common first questions:

| You use | In release 0.21 | Not tried yet |
| --- | --- | --- |
| GitHub | [Reads catalog files](/operators/catalog-files/) and [creates repositories](/operators/create-service/) | Creating a repository on GitHub.com |
| Okta or Entra ID, to sign in | [OpenID Connect](/operators/browser-sign-in/), with people from your catalog files | A tenant of either |
| Okta or Entra ID, to add and remove people | [Accepts what they send](/operators/provisioning/). Earlier releases do not | A tenant of either |
| Kubernetes | [Shows workloads](/operators/kubernetes/). A [Helm chart](/operators/deploy-kubernetes/) installs the portal | EKS, GKE and AKS clusters |

## What about our own plugins?

Seikika loads no Backstage plugins. [Decide what to build for each one](/operators/move-plugins/).

## Can we leave again?

If your catalog is `catalog-info.yaml` files, Seikika never changes them, and Backstage can read the same files. The [Backstage API](/connectors/backstage/surface/) also serves the whole catalog as Backstage entities.

The manifest, scorecards, actions, and the connectors, surfaces and components you wrote are made for Seikika. You would write them again. The permission model is a standard OpenFGA file. You also lose run records and values that people changed in the portal, unless you export them from Postgres.
