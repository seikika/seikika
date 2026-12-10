# @seikika/astro-report

Publish a Seikika catalog and scorecard snapshot in an Astro site. In your Astro project, install `@seikika/astro-report` and its Astro and Vue peers. Generate a snapshot with `seikika report <portal> -o web --out generated`, then add the integration to your Astro configuration.

```js
// astro.config.mjs
import { defineConfig } from 'astro/config';
import seikikaReport from '@seikika/astro-report';

export default defineConfig({
  integrations: [
    seikikaReport({
      data: new URL('./generated/report.json', import.meta.url),
      path: '/report',
    }),
  ],
});
```

Build or start your site and open `/report`. You should see the catalog and scorecards from the snapshot. Every reader can inspect the data embedded in the page. Publish only a snapshot approved for the site's audience.

## Add a logo and brand color

In a Seikika build that supports `portal.branding`, add either or both settings under the existing `portal` key in `seikika.yaml`. Use a portal title that names your organization so readers can identify it in the heading as well as the logo.

```yaml
portal:
  name: example
  title: Example engineering standards
  owner: group:platform
  seikika: "0.9"
  branding:
    logo: assets/logo.png
    color: "#635BFF"
```

Save a PNG or WebP for a light background inside the portal directory. The logo may be up to 256 KiB and 2048 pixels in either dimension. Paths resolve from the portal directory. Quote the six-digit hex color so YAML reads the leading `#` as part of the value.

From the portal directory, run `seikika validate .`, then run `seikika report . -o html --out preview.html` and open `preview.html`. Check the logo and the color of the header rule and current-view marker in light and dark mode. Seikika adjusts the two accents for contrast. If validation flags the logo, check its path, file type and size.

The hosted portal reads the same settings on startup. Regenerate the snapshot for Astro or a standalone report when the artwork changes. The snapshot carries the logo bytes, so the report can display them offline. Selecting a federated source keeps the viewing portal's identity. Remove a setting to restore its Seikika default, or remove the `branding` block to restore both defaults. For an existing hosted Postgres portal, use the normal policy replacement flow when deploying a changed manifest. [Roll out a shared policy](https://seikika.com/operators/access/#roll-out-a-shared-policy-on-postgres)

## API reference

### `@seikika/astro-report`

Call `seikikaReport(options)` and add the returned integration to `astro.config.mjs`. It installs the Astro Vue renderer if the project has none.

| Option | Behavior |
|---|---|
| `data` | Required path or file URL for `report.json`. Use a file URL to resolve from your Astro configuration. A relative string resolves from the process working directory. |
| `path` | Astro route pattern for the report. Defaults to `/report`. |
| `aliases` | Extra Astro route patterns that serve the same snapshot. Defaults to `[]`. Use aliases when moving a report and keeping existing URLs. |
| `layout` | Path or file URL for an Astro layout with a `title` prop and default slot. Defaults to the bundled document layout. |
| `extensions` | Local JS/TS registration module for catalog field and entity layout components. A file URL resolves relative to the Astro config. Omit it to use the standard view. |
| `routing` | `"hash"` (the default) or `"path"`. With `hash`, the report is one page and its address follows `#`, as in `/report/#catalog/Crate`. With `path`, the build writes a small page for every report address, as in `/report/catalog/Crate/`, publishes the snapshot once at `<path>/data.json`, and turns each alias into a page that forwards to `path`. Older `#` links still open at their new address. Choose `path` for a static host that serves each built page, such as GitHub Pages. |

Missing `data`, an invalid file URL or an unknown `routing` fails when configuring the integration. If Astro cannot read or parse the file while rendering the report, check that `data` points to the `report.json` from `seikika report -o web`.

For a custom Astro shell, the named `catalogExtensions(file)` integration provides the same bundled registry through `virtual:seikika-catalog-extensions`. Pass the `loadExtensions` function to the report app's `extensions` prop. It runs on entity navigation or the first catalog outlet, so a direct entity page can load data and widget code in parallel. A declaration array remains supported. The report integration configures this for its own routes.

### `@seikika/astro-report/extensions`

Export a local array satisfying `CatalogExtension[]` and pass its file URL as `extensions`. A `FieldExtension` selects a scalar by kind and field. A `LayoutExtension` projects each of the host's `catalogRegions` through a native named slot. Both mount synchronously in their own shadow root and release resources when their abort signal fires. These modules run as trusted page code.

The authoring guide includes the props, slots, version and fallback rules, installation from this source revision, and React, Svelte and Vue examples. [Catalog extension guide](../../examples/catalog-ui-extensions/README.md)

### `@seikika/astro-report/page.astro`

The report page renders the snapshot and mounts the Vue report in the browser. With hash routing, the integration registers this page at `path` and `aliases`. To render it from your own Astro route, configure the integration first. The page uses the layout and snapshot provided by the integration and takes no props or slots.

### `@seikika/astro-report/default-layout.astro`

Use this export to wrap content in the report's default Astro document layout. The optional `title` prop sets the browser tab title and defaults to `Seikika report`.

| Slot | Content |
|---|---|
| `default` | Page content inside the themed document body. |

### `@seikika/astro-report/app`

Mount the Vue report app on the client when a host supplies the snapshot as its `data` prop.
Use `initialRoute` to initialize a route without a hash. Pass `routing: { mode: "path", base: "/report" }`
when the host serves a page at every report address; the default keeps routes after `#`. Hosts with live APIs can pass
`requestAction` and `filterCatalog` callbacks. Set `embedded` when the host provides the header.

| Slot | Content |
|---|---|
| `tools` | Host controls with the current report route. |
| `pending` | Loading state when the `pending` prop is true. |
| `extra-view` | Host content for an `extraViews` route, with its route and report data. |
| `entity-tools` | Entity controls with its ID, source, and snapshot. |
| `overview` | Extra overview content with the report data and summary. |

### `@seikika/astro-report/types`

Use type-only imports for `ReportData`, the snapshot accepted by the app, and
`CatalogFilter`, the callback for filtering against a live snapshot.

## Develop the package

From the repository root:

- `pnpm build` refreshes the Rust-embedded Astro portal and offline report.
- `pnpm check` checks the shared components, hosted pages, report, and package catalog.
- `pnpm storybook` opens the shared component and page stories.
- `pnpm storybook:build` builds the static Storybook.
- `pnpm storybook:probe` checks all stories for runtime errors, mobile overflow, and serious accessibility violations across light and dark themes.
- `pnpm storybook:probe -- --contracts-only` checks the campaign hatch and unmeasured comparison in the same views.
- `pnpm docs:build` includes the report and Storybook in the docs artifact.

Fixtures in `fixtures/` come from Seikika for Seikika, the OpenFGA portal, and the repository starter. Run `pnpm --filter @seikika/astro-report fixtures` to regenerate them with the pinned Seikika tooling.
