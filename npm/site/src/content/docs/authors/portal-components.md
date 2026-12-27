---
title: Add your own component to entity pages
description: Build a React, Vue, Svelte or plain TypeScript component into a portal's entity pages.
sidebar:
  order: 6
---

You can add components to the pages of a kind in the catalog. A component is JavaScript that you build into the portal. It can use React, Vue, Svelte or no framework.

If you only need another arrangement of the standard sections, change the kind's `display` in the [manifest](/operators/manifest/). That needs no build.

## Choose where it appears

| `target` | `apiVersion` | What it does |
| --- | --- | --- |
| `field` | 1 | Draws one text, number or yes/no field of a kind |
| `layout` | 1 | Arranges the four parts of a kind's standard page |
| `block` | 2 | Adds a section that you place in the kind's `display.page` in the manifest |
| `page` | 2 | Arranges all sections of a kind's page |

Each declaration names its `kind`. A `block` may leave it out to fit any kind. In Backstage terms, this replaces `EntitySwitch` and `isKind`.

Your component receives its data as properties, in place of `useEntity`. Every component gets `entityId`, `kind`, `locale` and `timeZone`. A `field` also gets `value`. A `block` or `page` gets the entity's `fields` and `view.owner`, and a `block` gets the `params` from the manifest.

## Write a component

This example draws the `lifecycle` field of a Component in bold. Save it as `catalog.ts` in your own project.

```ts
import type { CatalogExtension } from "@seikika/astro-report/extensions";

export default [{
  apiVersion: 1, id: "acme/lifecycle", target: "field", kind: "Component", field: "lifecycle",
  mount(element, props) {
    const label = document.createElement("strong");
    label.textContent = String(props.value);
    element.append(label);
  },
}] satisfies CatalogExtension[];
```

`mount` runs at once and gets an `AbortSignal` as its third argument. Remove listeners and unmount your framework when it aborts. For type checking, map `@seikika/astro-report/extensions` to `npm/report-ui/src/extensions/contract.ts` of your checkout under `paths` in `tsconfig.json`. The build does not need it. Return `false` from `mount` to use the standard view for a value that you do not handle. For a framework, copy the small adapters from the [worked example](https://github.com/seikika/seikika/tree/main/examples/catalog-ui-extensions), which has a component in each one.

## Add a card

A Backstage card is a `block`. This one shows a link from the entity's `runbook` field:

```ts
import type { CatalogExtension } from "@seikika/astro-report/extensions";

export default [{
  apiVersion: 2, id: "acme/runbook", target: "block", kind: "Component",
  requires: ["fields.runbook"],
  mount(element, props) {
    const link = document.createElement("a");
    link.href = String(props.fields.runbook);
    link.textContent = String(props.params.label);
    element.append(link);
  },
}] satisfies CatalogExtension[];
```

Place it in the kind's page by its `id`, with its `params`. `after` names the section it follows. `seikika display show Component --resolved` prints the sections that the page has.

```yaml
kinds:
  - name: Component
    display:
      page:
        sections:
          - id: runbook
            after: what
            question: How do I operate it?
            blocks:
              - acme/runbook: {label: Open the runbook}
```

## Read from your own backend

A component can ask a [surface](/operators/surfaces/#run-your-own-backend-as-a-surface) of the same portal. The browser sends the reader's sign-in with the request.

```ts
const answer = await fetch(`/x/notes/entities/${encodeURIComponent(props.entityId)}`, { signal });
```

A local portal in `dev` mode has no sign-in, so this request gets HTTP 401. While you develop, add the header `x-seikika-user` with the name that you use in `?as=`. Remove it before you deploy.

To change something with a `POST`, repeat the value of the `__Host-seikika-csrf` cookie in the `x-seikika-csrf` header. On `127.0.0.1` without HTTPS, the cookie is called `seikika-csrf`.

## Build it into the portal

You need a [source checkout and its toolchain](/start/install/#build-from-source). A released `seikika` program or container image cannot load components. From the checkout root, give the absolute path of your module:

```sh
pnpm install --frozen-lockfile
SEIKIKA_UI_EXTENSIONS=/path/to/catalog.ts pnpm build
cargo build --locked
```

`target/debug/seikika` now contains your component. Open an entity of the kind you named to see it. Build again when you change a component or upgrade Seikika. To deploy it, make your own container image with that program.

## What a component can and cannot do

- It runs in the page with the reader's own access. There is no sandbox, so review it as you review the portal itself.
- It can send requests to the portal only. To show data from another system, put the data in the catalog with a [connector](/authors/connectors/), or answer it from a [surface](/operators/surfaces/).
- It cannot add a page with its own address or a menu entry.
- If `mount` throws an error or the `apiVersion` is unknown, the page shows the standard view.

Seikika is before version 1.0 and has published no deprecation period for this contract. Test your component against each release before you deploy it.
