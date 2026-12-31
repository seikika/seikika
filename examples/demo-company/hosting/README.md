# Host the made-up company

One container holds the whole demo, so it needs no database, secret or network. Visitors reach it through
a small Cloudflare Worker, which starts it, waits for it and lets it sleep after half an hour without visitors.

This is about [the box](../../../docs/design/seikika-and-tools.md): it carries the [example](../README.md) in the released Seikika image.

| File | What it does |
|---|---|
| [Dockerfile](Dockerfile) | Adds Node and the example to `ghcr.io/seikika/seikika` |
| [worker.mjs](worker.mjs) | Starts the container without internet access and passes requests on |
| [wake.mjs](wake.mjs) | Waits for the portal. A visitor who comes too early sees "The demo is starting" |
| [wrangler.toml](wrangler.toml) | One container at most, on a `standard-1` machine |

## Try it on your machine

You need Docker and Node 24. Run both from this directory. The first starts the Worker and its container,
the second only packs them.

```sh
npm exec --yes wrangler@4.171.0 -- dev
npm exec --yes wrangler@4.171.0 -- deploy --dry-run
```

The container alone runs anywhere. From the repository root:

```sh
docker build -f examples/demo-company/hosting/Dockerfile -t seikika-demo-company .
docker run --rm -p 8080:8080 seikika-demo-company
```

## Deploy

```sh
npm exec --yes wrangler@4.171.0 -- deploy
```

It prints a `workers.dev` address.

## Check it

On the machine or on `workers.dev`, check that a service page opens, that a request can be previewed, and
that submitting it ends with "The demo stops here". Then give the Worker its own address as a custom domain.
Put no sign-in in front of it: the front door refuses everything except reads and previews.

To move to a new Seikika release, change the image's version and digest in the Dockerfile and deploy again.
