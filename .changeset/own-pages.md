---
"seikika": minor
"@seikika/astro-report": minor
---

Add your own pages and components without building Seikika

- `ui.bundles` in the manifest names a directory of built JavaScript. The published program and container image serve it to signed-in readers. It had no effect before.
- A `page:<name>` mount adds a page with its own address and menu entry. This is a preview, so it can change in a minor release. The component gets the mount's settings under `with`, keeps a reader's choices in the address, and asks the portal as the reader.
- A package can carry pages and components. `packages/tools/cloud-costs` shows what each team's components cost, and `packages/tools/links` is a page of links from settings. Pages of a downloaded package load only with a current pin in `seikika.lock`, which `seikika install` writes.
- With development sign-in, saving a file and reloading the page shows the change.
