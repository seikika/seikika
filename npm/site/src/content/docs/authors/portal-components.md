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

The page leaves the card out when the entity has no value for a field in `requires`, or when the reader may not see it.

Place the card by its `id`, with its `params`, in the portal's manifest. This works for any kind, also one that a package defines, such as the Backstage package's `Component`. `after` names the section it follows. `seikika display show Component --resolved --portal portal` prints the sections that the page has. `validate` does not know which components your build contains. If a card is missing, look in the browser's console.

```yaml
display:
  pages:
    Component:
      sections:
        - id: runbook
          after: good
          question: How do I operate it?
          blocks:
            - acme/runbook: {label: Open the runbook}
```

A card stands in its own shadow root, so the page's styles do not reach it, and its own do not leave it. The portal's security policy blocks `<style>` elements and `style` attributes. Adopt a style sheet instead:

```ts
const sheet = new CSSStyleSheet();
sheet.replaceSync("a { color: var(--accent); }");
(element.getRootNode() as ShadowRoot).adoptedStyleSheets = [sheet];
```

These variables follow the reader's theme: `--fg`, `--muted`, `--card`, `--line` and `--accent`. To link to an entity, use `#entity/` and `encodeURIComponent(id)`. To keep a reader's choice, such as a period, write it after the entity with `history.replaceState`, as in `#entity/ID?acme-period=7`. It survives a reload, and **Share** copies it.

## Read from your own backend

A `block` or `page` can ask a [surface](/operators/surfaces/#run-your-own-backend-as-a-surface) of the same portal. Use `props.fetch`. It takes what the browser's `fetch` takes and signs the request in as the reader, in every sign-in mode and for a `POST` too. In a report file it is `undefined`, because a file has no portal behind it.

This card shows notes to the people the backend answers. `hide()` takes it off the page for everyone else, with its section. The section's heading shows until your backend answers.

```ts
import type { CatalogExtension } from "@seikika/astro-report/extensions";

export default [{
  apiVersion: 2, id: "acme/notes", target: "block",
  mount(element, { entityId, fetch, hide }, signal) {
    if (!fetch) return false;
    const url = `/x/notes/entities/${encodeURIComponent(entityId)}`;
    const list = document.createElement("ul");
    const add = document.createElement("button");
    add.textContent = "Add a note";
    async function show(options?: RequestInit) {
      const answer = await fetch!(url, { ...options, signal });
      if (!answer.ok) return hide();
      const { notes }: { notes: string[] } = await answer.json();
      list.replaceChildren(...notes.map(note => Object.assign(document.createElement("li"), { textContent: note })));
    }
    add.onclick = () => show({ method: "POST", body: prompt("Note") ?? "" });
    element.append(list, add);
    show().catch(() => { if (!signal.aborted) hide(); });
  },
}] satisfies CatalogExtension[];
```

The [surfaces guide](/operators/surfaces/#a-complete-surface) has the backend.

## Build it into the portal

To check the types first, save this as `tsconfig.json` beside your module and run `tsc -p .`:

```json
{
  "compilerOptions": {
    "strict": true, "noEmit": true, "target": "es2022", "module": "esnext", "moduleResolution": "bundler",
    "lib": ["es2023", "dom", "dom.iterable"],
    "paths": {"@seikika/astro-report/extensions": ["/path/to/seikika/npm/report-ui/src/extensions/contract.ts"]}
  },
  "include": ["catalog.ts"]
}
```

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
