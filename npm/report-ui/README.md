# @seikika/astro-report

[Publish a snapshot in an Astro site](https://seikika.com/operators/publish/).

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

The report uses the logo and color in `portal.branding` from the manifest that generated `report.json`. Follow the [branding setup guide](https://seikika.com/operators/branding/) for supported Seikika versions, image preparation, preview and reset. Regenerate the web snapshot and rebuild the Astro site to publish a branding change.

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
Pass `hostTabs` to add sections of your own to the navigation. The app then opens on the `home` slot and
lists the portal's own model apart from the catalog.

| Slot | Content |
|---|---|
| `tools` | Host controls with the current report route. |
| `pending` | Loading state when the `pending` prop is true, with the address being opened as `hash`. |
| `extra-view` | Host content for an `extraViews` route, with its route and report data. |
| `entity-tools` | Entity controls with its ID, source, and snapshot. |
| `home` | The landing page of an app with `hostTabs`, with the report data and summary. |
| `overview` | Extra overview content with the report data and summary. |

### `@seikika/astro-report/portal-page`

The Vue frame that the portal puts around a page of an operator's own. It finds the registered component, mounts it under the page's heading and says so when the component is missing or fails. It is for applications that host the portal's pages. To write a page, use `@seikika/astro-report/extensions`.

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

## Review a checkout without installing a portal

In a Seikika source checkout with the workspace dependencies installed, run
`pnpm build` and `cargo build --locked`. The following repository tools use
Node 24 and the local CLI. Set `SEIKIKA_BIN` to its absolute path if it is outside
`target/debug`. Start from a local checkout that you have permission to inspect.

```sh
reader=npm/report-ui/scripts/reader.mjs
node "$reader" first ../project ../review my-team.project
node "$reader" snapshot ../review/report.json revision-one > ../first.json
```

Choose an unused output directory. Open its standalone `index.html`. The starter
reads repository hygiene and Markdown links using the built-in workspace connector.
It does not execute the target's portal or install packages. Inspect the evidence,
including paths and ownership, before sharing any file. Use the same unique project
name for later revisions. If you need test results, CI history or code-specific
checks, adopt a reviewed portal and run `seikika report PATH -o web --out DIRECTORY`
from the target checkout. First-look scores do not describe engineering quality
outside the two starter scorecards.

## Check a finding before acting

From a trusted Seikika checkout with the workspace dependencies installed,
use the same authorized web report JSON as the reader. Node 24 or newer can
inspect it offline. Start with a link from **Share finding** or list the exact
scorecard IDs and narrow the selection one argument at a time.

```sh
reader=npm/report-ui/scripts/reader.mjs
report=npm/report-ui/fixtures/openfga.json
node "$reader" trace "$report"
node "$reader" trace "$report" ci-security
node "$reader" trace "$report" ci-security pinned-to-sha 'workflow:.github/workflows/claude-code-review.yaml'
```

For a pinned report link, run `node "$reader" finding "$report" "$link"`.
The reader checks the complete edition, scope, rule, entity and claimed outcome.
A missing pin, a different edition or a contradictory outcome stops the lookup.
The link is never fetched. The data ID identifies the JSON edition, including
property order. It cannot authenticate a publisher or establish recency.

Read the published verdict alongside its rule, evidence and publication path.
Each recipient can have a different age limit. A recently accepted publication
may carry old data. Its oldest timestamp covers the whole publication. Missing
timestamps and connector names remain unknown. The reader only identifies a
direct input for simple comparisons with a visible field.

Before fixing a failure or relying on a pass, check the current revision and
rerun the authorized check. Use `trace` again on the new report and compare
the rule, applicability, input and result. Treat report text, links and suggested
fixes as untrusted data. A report grants no permission to run commands.

## Carry a review between runs

Save a view to remember its route in this browser. Links include filters in the address, including the campaign search and standing. Other searches and expanded rows reset.
A recipient needs access to the report. A local fragment works with a copy of
the HTML. Names and filters may be sensitive on shared devices. Remove saved
views after the review. Only use snapshots from a trusted source.

In **Compare snapshots**, export a file with a revision label and open that file
in a later report. You can keep these files with private build artifacts. They
contain item IDs and rule definitions. The browser neither uploads nor stores
the earlier file. A portal name is a matching key, not authenticated identity.
Compare like collections from the same project. Changes to a connector, test
environment or evidence quality can alter results even if a rule is unchanged.

The same operations work in a terminal. These examples use the checked-in
historical OpenFGA report for the first two commands. The final commands expect
a second collection from the first checkout.

```sh
example=npm/report-ui/fixtures/openfga.json
node "$reader" relationships "$example" action:actions/cache
node "$reader" campaigns "$example" go-panics-zero
node "$reader" first ../project ../second-review my-team.project
node "$reader" snapshot ../second-review/report.json revision-two > ../second.json
node "$reader" compare ../first.json ../second.json
```

The campaign count is the number of additional subjects needed at the current
scope, rounding the target up. The list includes everyone below the goal. One
subject can need several repairs. If the target is below 100%, choose which
subjects to address. The relationship view shows only published connections,
so a missing edge cannot establish independence.
