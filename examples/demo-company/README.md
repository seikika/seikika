# A made-up company to look around in

A portal as a developer at a company of six teams would see it: 33 components with owners, APIs, documentation,
builds, on-call people and a form that asks for a new service. Everybody can browse it without signing in, as Ada,
a developer in the Payments team. Acme and its people are invented.

This example is about [the box](../../docs/design/seikika-and-tools.md): what one portal shows when its catalog, documents, tool panels and actions are set up.

## Run it

You need Node 22 or newer and OpenFGA. From the repository root:

```sh
cargo build -p seikika-cli -p seikika-connector-git-files -p seikika-connector-github \
  -p seikika-connector-http -p seikika-connector-runner -p seikika-connector-assessments
SEIKIKA_OPENFGA_BIN=$(command -v openfga) node examples/demo-company/serve.mjs
```

Open <http://127.0.0.1:8080>. It also uses the two ports above that. Set `PORT` to choose another, and
`SEIKIKA_BIN_DIR` to use programs you did not build here.

| To see | Go to |
|---|---|
| Who owns a service, and who is on call | Search for `payments service` |
| What uses it | **How does it fit in?** on the same page |
| Its documentation and API | The links under **Documentation**, and **Provides APIs** |
| A build that failed | The page of **Pricing** |
| How to ask for a new service | **Create and request** |
| What is missing before a service is ready | **Scorecards** |

## What is real

| Part | In this example |
|---|---|
| The portal, its connectors, permissions and checks | Real. It is the server that you would run |
| `catalog/` | One folder for each repository, with the files that Backstage reads |
| GitHub and PagerDuty | [stand-in.mjs](stand-in.mjs) answers in their place, with invented builds and people. It refuses every write |
| Signing in | [visitor.mjs](visitor.mjs) stands in front and adds Ada's token to each request |

`visitor.mjs` passes on only reads and the preview of a request, so visitors cannot leave texts for each other.
A request that somebody submits ends there with a message. Links to Acme's other tools lead to a page that says that they are made up.

## Host it

[hosting/](hosting/README.md) puts all of it in one container behind a Cloudflare Worker.

## Check it

```sh
node --test examples/demo-company/demo.test.mjs
```
