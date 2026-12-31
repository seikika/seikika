# Own pages and components, with the published program

A portal with three pages of its own in the menu and two blocks on each component's page. Nothing here is built:
the portal serves the JavaScript as it stands.
[Add your own](https://seikika.com/next/authors/portal-components/) · [Design](../../docs/design/ui-bundles.md)

| File | Holds |
| --- | --- |
| [`ui/acme.js`](ui/acme.js) | The portal's own page, **Teams**, and a block |
| [`seikika.yaml`](seikika.yaml) | Where the module is, the page's name and title, and the place of each block |
| [`cloud-costs`](../../packages/tools/cloud-costs/README.md) | A package that brings the page **Cloud costs** and a chart |
| [`links`](../../packages/tools/links/README.md) | A package that brings a page of links from settings |
| [`catalog/`](catalog/), [`fixtures/`](fixtures/) | Made-up components, and what they cost |

From the root of a checkout, with a `seikika` that has this feature on your path:

```sh
seikika serve examples/portal-pages --fixtures
```

Open <http://127.0.0.1:3000/#page/teams>. Change a word in `ui/acme.js` and reload the page to see it. The server
also tries to read the costs from the made-up address in `seikika.yaml`, which fails, and shows the ones in
`fixtures/`.

`seikika validate examples/portal-pages` checks the settings, and `mise run acceptance:ui-bundles` reads these pages in a
browser. For components in React, Svelte or Vue, build
one module as [the framework example](../catalog-ui-extensions/README.md) does, and name it the same way.
