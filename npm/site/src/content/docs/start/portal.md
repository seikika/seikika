---
title: Explore a portal
description: Open a local catalog, check repository ownership, and explain a scorecard result.
sidebar:
  order: 5
---

To put your own services in a portal, go to [See your own services](/start/your-services/) instead. It needs no source checkout.

The service descriptor names one team. The CODEOWNERS file names another. Who should you contact about a failing check? Run the local example to investigate. If you want to browse first, open the hosted demo in your browser.

To preview your own logo and color, follow [Brand a portal or report](/operators/branding/).

## Try the hosted demo

[Open the hosted demo](https://demo.seikika.com/) and select **Catalog** to browse public repositories, workflows, and standards. It is Seikika's portal over its own code, with one service and no teams, APIs or builds. To see a service catalog, [use your own services](/start/your-services/). Open **Public scorecards** for the scorecard definitions and rule evidence when the portal publishes them. **Operations** requires an approved Cloudflare account and portal admin access.

Anyone can [browse the public organization scorecards](/demo/organization/). Open the Workflow security track to see which checks passed and what needs attention.

Follow a request from the demo in its [live runtime dashboard](/demo/observability/).

## Run a local portal

Run a portal with practice data and find out why a repository has no verified owner. You need a Bash terminal, a [Seikika source checkout and CLI](/start/install/#build-from-source), and the [OpenFGA server binary](https://github.com/openfga/openfga/releases/tag/v1.23.1). The example uses OpenFGA to show the same permission checks a deployed portal can apply.

## 1. Start the portal

From the Seikika source directory, set `SEIKIKA_OPENFGA_BIN` to the absolute path of your OpenFGA binary. Then run:

```bash
seikika serve examples/reference-portal --fixtures --listen 127.0.0.1:8080
```

Keep this terminal open. The server uses sample data called **fixtures** and stores the catalog in memory. The address accepts connections from your machine only.

Open [the local portal as Alice](http://127.0.0.1:8080/?as=alice) in your browser. The `as` query parameter selects the fixture identity in the local development server. You can also check that the catalog is ready from a second terminal:

```bash
curl -fsS http://127.0.0.1:8080/readyz
```

Look for `"ready":true` and a snapshot identifier. If the server fails to start, see [portal troubleshooting](/start/troubleshooting/#running-a-portal).

## 2. Check an ownership claim

In the second terminal, make sure `seikika` is on `PATH`. Query the catalog as Alice:

```bash
seikika owner repository:ledger --url http://127.0.0.1:8080 --as alice
```

The result shows that the ownership claim is unverified. The repository's descriptor names `group:payments`, but its CODEOWNERS rule for the descriptor names `@acme/platform`. The portal shows the mismatch so the team can decide which file to fix.

## 3. Explain a score

Ask why Bob's repository reached bronze for ownership.

```bash
seikika score repository:checkout-web --url http://127.0.0.1:8080 --as bob
seikika explain repository:checkout-web --rule ownership/branch-protected \
  --url http://127.0.0.1:8080 --as bob
```

The explanation shows `defaultBranchProtected: false`. Branch protection is a silver rule in this portal. The failed rule keeps the repository at bronze.

The same fixture in the report shows the rule, its evidence, and the suggested repair. [Reproduce the report](/connectors/github/example/)

![The checkout-web branch protection rule fails because its default branch is unprotected.](/connectors/screens/github.png)

Press **Ctrl+C** in the first terminal to stop the portal. Continue with the [HTTP API reference](/users/api/), [MCP guide](/agents/reads/), or [deployment guide](/operators/deploy/).
