---
title: Add your own pages and components
description: Put a page of your own in the portal's menu, or a component on its entity pages, in JavaScript or a framework.
sidebar:
  order: 6
---

You can add pages to the portal's menu, and components to the pages of a kind in the catalog. Each is JavaScript that runs in the reader's browser. It can use React, Vue, Svelte or no framework.

If you only need another arrangement of the standard sections, change the kind's `display` in the [manifest](/operators/manifest/). That needs no code.

In the Next edition, the released program and container image serve your JavaScript from the portal's own files. In release 0.23 and earlier you [build it into the program](#build-it-into-the-program), and there are no pages of your own. Served modules and pages are a preview: they can change in a minor release, and its changelog says so. To see which one you have, run `seikika validate` on a manifest with `ui.bundles`: a program without this feature warns that the setting has no effect.

## Add a page

This page lists the teams and counts their components. It is plain JavaScript, so there is nothing to build. Save it as `ui/acme.js` beside your `seikika.yaml`:

```js
export default [{
  apiVersion: 2, target: "portal-page", id: "acme/teams",
  mount(element, page, signal) {
    element.textContent = "Reading the teams…";
    const list = async kind => {
      const answer = await page.fetch(`/v1/entities?kind=${kind}&limit=1000`, { signal });
      if (!answer.ok) throw new Error("the portal answered " + answer.status);
      return (await answer.json()).items;
    };
    Promise.all([list("Group"), list("Component")]).then(([teams, components]) => {
      const lines = teams.map(team => {
        const link = document.createElement("a");
        link.href = "#entity/" + encodeURIComponent(team.id);
        link.textContent = team.fields.title ?? team.id;
        const line = document.createElement("li");
        line.append(link, ": " + components.filter(c => c.fields.owner === team.id).length);
        return line;
      });
      const all = document.createElement("ul");
      all.append(...lines);
      element.replaceChildren(all);
    }).catch(error => { if (!signal.aborted) element.textContent = "Could not read the teams: " + error.message; });
  },
}];
```

Name the module and the page in `seikika.yaml`:

```yaml
ui:
  bundles:
    - name: acme
      path: ui
      entry: acme.js
      mounts:
        - slot: page:teams
          title: Teams
          component: acme/teams
```

Run `seikika validate`, then restart the portal. **Teams** is in its menu, at `#page/teams`. With development sign-in, the portal reads the file again when you reload the page, so you see each change without a restart. After a change to `seikika.yaml`, restart it.

The portal writes the title above your page. Your `mount` gets the element to fill, these properties, and a signal that aborts when the reader leaves:

| Property | Type | Holds |
| --- | --- | --- |
| `fetch` | Function | The browser's `fetch`, for addresses of this portal. It asks as the reader, so the answer has only what they may see |
| `with` | Object | The settings under `with` in the mount, as you wrote them. Every signed-in reader can see them, so they hold no secret |
| `query` | Object of texts | What the page's address carries after `?`. `#page/teams?team=web` gives `{team: "web"}`. Anyone can send a reader a link, so show these texts as text and never as HTML |
| `setQuery(query)` | Function | Replaces what the address carries, so that a link and a reload bring a reader's choice back. An empty value is left out. It adds no step for the Back button, and your page is not mounted again |
| `num(value)` | Function | A number as the portal writes it, for people to read. How it looks can change |
| `locale`, `timeZone` | Text | How this browser writes dates and numbers |
| `name`, `title` | Text | What the mount says |

A list answers with at most 1,000 items. If `next_cursor` in the answer is not `null`, ask again with it as `cursor`. An owner is the ID of an entity, such as `group:default/payments`, also where `catalog-info.yaml` says `payments`. [Everything you can ask](/users/api/)

### Give it the portal's look

Your page is part of the portal's document. Plain headings, tables, form fields and `<section>` elements look like the portal's own, in light and dark, and change when the portal's look does. To name a style yourself, use the classes `sk-button` and `sk-badge`, and the variables `--fg`, `--muted`, `--card`, `--line` and `--accent`, which follow the reader's theme. The portal's other classes, and everything outside your element, can change in any release. The portal's security policy blocks `<style>` elements and `style` attributes. Add a style sheet to the document instead, and start each selector with a class of your own:

```js
const sheet = new CSSStyleSheet();
sheet.replaceSync(".acme-teams { display: grid; gap: 12px; }");
document.adoptedStyleSheets.push(sheet); // once, beside the default export
```

If the page says that it could not be opened, look in the browser's console. A mistake in one module leaves the portal's pages and other modules working.

## Use a framework or TypeScript

Build one ES module with your own tools, and name the result as `entry`. This page and card are in React. Save them as `calendar.tsx`:

```tsx
import { useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import type { CatalogExtension, PortalPageProps } from "@seikika/astro-report/extensions";

function show(element: HTMLElement, signal: AbortSignal, node: ReactNode) {
  const root = createRoot(element);
  root.render(node);
  signal.addEventListener("abort", () => root.unmount(), { once: true });
}

function Calendar({ page }: { page: PortalPageProps }) {
  const [team, setTeam] = useState(page.query.team ?? "");
  const choose = (value: string) => { setTeam(value); page.setQuery({ team: value }); };
  return (
    <>
      <label>Team <input value={team} onChange={event => choose(event.target.value)} /></label>
      <p>{team ? `${team} releases on Tuesday.` : "Name a team."}</p>
    </>
  );
}

export default [
  {
    apiVersion: 2, target: "portal-page", id: "acme/calendar",
    mount: (element, page, signal) => show(element, signal, <Calendar page={page} />),
  },
  {
    apiVersion: 2, target: "block", id: "acme/next-release", kind: "Component",
    mount: (element, props, signal) => show(element, signal, <p>Owned by {String(props.fields.owner)}</p>),
  },
] satisfies CatalogExtension[];
```

Build it with esbuild:

```sh
npm install react react-dom esbuild
npx esbuild calendar.tsx --bundle --format=esm --jsx=automatic --minify --outfile=ui/calendar.js
```

The page needs a [mount](#add-a-page), and the card a [place on the entity's page](#add-a-card). For Vue and Svelte, see the [worked example](https://github.com/seikika/seikika/tree/main/examples/catalog-ui-extensions).

The portal publishes the scripts, style sheets, images and fonts in the directory of the entry module and below it to its signed-in readers. It leaves out sources, source maps, hidden files and `node_modules`. Keep the built files in a directory of their own.

Commit the built files, or build them in the pipeline that makes your container image. `seikika validate` fails when the directory is missing.

## Choose where it appears

| `target` | `apiVersion` | What it does |
| --- | --- | --- |
| `field` | 1 | Draws one text, number or yes/no field of a kind |
| `layout` | 1 | Arranges the four parts of a kind's standard page |
| `block` | 2 | Adds a section that you place in the kind's `display.page` in the manifest |
| `page` | 2 | Arranges all sections of a kind's page |
| `portal-page` | 2 | Is a [page of its own](#add-a-page) in the menu, in the Next edition |

Each declaration for an entity page names its `kind`. A `block` may leave it out to fit any kind. In Backstage terms, this replaces `EntitySwitch` and `isKind`.

A component on an entity page receives its data as properties, in place of `useEntity`. It gets `entityId`, `kind`, `locale` and `timeZone`. A `field` also gets `value`. A `block` or `page` gets the entity's `fields` and `view.owner`, and a `block` gets the `params` from the manifest.

## Write a component

This example draws the `lifecycle` field of a Component in bold. Save it as `catalog.ts` in your own project, and [build it](#use-a-framework-or-typescript). It needs no mount: name the bundle with its `path` and `entry` alone.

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

`mount` runs at once and gets an `AbortSignal` as its third argument. Remove listeners and unmount your framework when it aborts. The build does not need the [types](#check-the-types). Return `false` from `mount` to use the standard view for a value that you do not handle. A `field`, a `layout` and an entity `page` must be drawn when `mount` returns: in React, wrap the first `render` in `flushSync` from `react-dom`.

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

Place the card by its `id`, with its `params`, in the portal's manifest. This works for any kind, also one that a package defines, such as the Backstage package's `Component`. `after` names the section it follows. `seikika display show Component --resolved --portal portal` prints the sections that the page has. `validate` does not know which components your module contains. If a card is missing, look in the browser's console: a component that fails, or draws nothing, goes with its heading.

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

A `portal-page`, a `block` or a `page` can ask a [surface](/operators/surfaces/#run-your-own-backend-as-a-surface) of the same portal. Use `props.fetch`. It takes what the browser's `fetch` takes and signs the request in as the reader, in every sign-in mode and for a `POST` too. In a report file it is `undefined`, because a file has no portal behind it.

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

## Check the types

The types are in one file without imports. Download it beside your module:

```sh
types=https://raw.githubusercontent.com/seikika/seikika/main/npm/report-ui/src/extensions/contract.ts
curl --fail --output seikika-contract.ts "$types"
```

Take it from the tag of your release, such as `v0.22.0` in place of `main`, when that has what you use. Then save this as `tsconfig.json` and run `npx tsc -p .`:

```json
{
  "compilerOptions": {
    "strict": true, "noEmit": true, "target": "es2022", "module": "esnext", "moduleResolution": "bundler", "jsx": "react-jsx",
    "lib": ["es2023", "dom", "dom.iterable"],
    "paths": {"@seikika/astro-report/extensions": ["./seikika-contract.ts"]}
  },
  "include": ["*.ts", "*.tsx"]
}
```

## Build it into the program

You need this in release 0.23 and earlier, and to show components in a report that has no portal behind it. Take a [source checkout and its toolchain](/start/install/#build-from-source). From the checkout root, give the absolute path of your module:

```sh
pnpm install --frozen-lockfile
SEIKIKA_UI_EXTENSIONS=/path/to/catalog.ts pnpm build
cargo build --locked
```

`target/debug/seikika` now contains your component. Open an entity of the kind you named to see it. Pages of your own need the portal's `ui.bundles`. Build again when you change a component or upgrade Seikika. To deploy it, make your own container image with that program.

## What a component can and cannot do

- It is code of the portal, without a sandbox. The portal loads all of its components once a reader opens a component's page or a page like yours, also for administrators and approvers, and it can read and do what that reader can. Let only people you trust to run the portal change its files. The same holds for a package that brings a page.
- From release 0.24, a page or component from a package on GitHub or in a registry loads only with a current pin in `seikika.lock`, which `seikika install` writes. Without one the portal leaves it out, and `seikika validate` warns.
- It can fetch data from the portal only. This does not contain code you do not trust, which can still send data to another site through a link or a new window. To show data from another system, put the data in the catalog with a [connector](/authors/connectors/), or answer it from a [surface](/operators/surfaces/).
- A guest of a public catalog does not get the modules that the portal serves. A report file shows the standard view, unless you build the component into the program that writes it.
- If `mount` throws an error or the `apiVersion` is unknown, the page shows the standard view.

Seikika is before version 1.0 and has published no deprecation period for this contract. Test your component against each release before you deploy it.
