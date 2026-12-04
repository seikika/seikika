# Extend the catalog with React, Svelte or Vue

Use this authoring kit to change how an entity owner reads a catalog field or an entity detail page. It is a frontend fitting for the Seikika box. The example builds one local ES module. The live portal, an Astro-hosted report and a portable CLI report can all use it.

| Framework | Datetime field on Repository | Four-region layout | Live fixture, Astro host, offline HTML |
| --- | --- | --- | --- |
| React | `releasedAt`, with a keyboard-operable UTC toggle | Group | Both scenarios |
| Svelte | `nextReviewAt` | Repository | Both scenarios |
| Vue | `observedAt` | User | Both scenarios |

Version 2 of the contract adds two more, both on GitHubApp:

| Framework | Block placed from YAML | Page |
| --- | --- | --- |
| React | `example/permission-list`: the app's permissions, in a *What may this app do?* section the fixture's page spec adds | |
| Vue | | `example/app-page`: the host's sections in two columns |

The page renders one native slot per section of the kind's page, and the host draws each section into its slot, so the YAML page still decides what each section shows. The block's `text` parameter is a `${…}` template the core evaluates, so MCP's Markdown reads the same sentence. `seikika display eject GitHubApp` writes a starting page like this one.

The selectors are operator choices. Change the kind on a layout declaration to use that implementation for a different kind. Only one layout can occupy a given kind. All three fields are shown together on Payments API. The example requires JavaScript in the browser.

## Run the working example

Use a checkout with this change, the repository's Node, pnpm and Rust toolchains, and Chromium for Playwright. From the repository root:

```sh
pnpm install --frozen-lockfile
pnpm --filter @seikika/astro-report exec playwright install chromium
examples/catalog-ui-extensions/check.sh
```

You can set `PLAYWRIGHT_CHROMIUM_EXECUTABLE` to an installed Chromium. With `SEIKIKA_OPENFGA_BIN` pointing at the local OpenFGA executable, the check also compares the redacted and authorized views of the same User field. The script installs the private example's locked dependencies, builds its components, checks the workspace, rebuilds both embedded clients and the local Rust binary, then runs the real browser checks. It uses a temporary reference portal, fixture identity and loopback services. Redistributing this example package is unnecessary.

To explore the resulting binary, run the commands below from the same checkout. The first command prints a fresh temporary portal path. The fixture adds three native scalar fields to a copy of the reference portal.

```sh
portal_dir=$(node examples/catalog-ui-extensions/fixture.mjs)
target/debug/seikika serve "$portal_dir" --fixtures --listen 127.0.0.1:3000
```

Open `http://127.0.0.1:3000/e/repository%3Apayments-api?as=alice`. Follow the owner link for the React layout. Open the User catalog and select Alice for the Vue layout. The group and user pages demonstrate regions that can legitimately be empty. On Checkout Web, the release date is `pending` and the normal field renderer displays it.

For a single-file report, stop the fixture server and use the same portal path:

```sh
target/debug/seikika report "$portal_dir" --fixtures -o html --out "$portal_dir/report.html"
```

The file contains the snapshot, client and styles. To preview it on a machine with managed Chromium, copy only the exported HTML into a temporary directory and serve it on loopback:

```sh
preview_dir=$(mktemp -d)
cp "$portal_dir/report.html" "$preview_dir/index.html"
python3 -m http.server 4173 --bind 127.0.0.1 --directory "$preview_dir"
```

Open `http://127.0.0.1:4173/#entity/repository%3Apayments-api` and activate **Show UTC**. Stop the server with Ctrl+C. A Node equivalent is `npx serve@14.2.4 --no-port-switching --listen tcp://127.0.0.1:4173 "$preview_dir"`. The automated check opens a fresh browser context, blocks service workers and rejects every request after the initial HTML. It exercises hash navigation and all three frameworks.

## Install and register an extension

Use a pinned, reviewed dependency or local module. The SDK entry point in this branch is `@seikika/astro-report/extensions`. A consumer can pack the two workspace packages locally with `pnpm --filter @seikika/ui --filter @seikika/astro-report pack --pack-destination /absolute/existing/directory` and install both tarballs together with their Astro and Vue peers. The SDK revision described here is available in this checkout.

For an Astro site, add a local registration module to the existing report integration:

```js
import { defineConfig } from "astro/config";
import seikikaReport from "@seikika/astro-report";

export default defineConfig({
  integrations: [seikikaReport({
    data: new URL("./generated/report.json", import.meta.url),
    path: "/catalog-demo",
    extensions: new URL("./catalog-extensions.ts", import.meta.url),
  })],
});
```

A registration file can re-export a compiled dependency or combine arrays from several packages. For this example, point `extensions` at its built `dist/catalog.js`. The existing `layout` integration option still selects the outer Astro document. The catalog layout target controls the entity body inside the report.

For the embedded portal and CLI report, build both with the same **absolute** registration path. Each package's build runs with its own working directory:

```sh
SEIKIKA_UI_EXTENSIONS="$PWD/examples/catalog-ui-extensions/dist/catalog.js" pnpm build
cargo build --locked
```

The binary now includes those components. To restore the standard binary, build again with the variable unset and rerun Cargo. Rebuild after changing registrations. The runtime takes no module URL from an entity, snapshot, route, or request. The stock build does not install the demo frameworks.

## Write a field

Default-export an array of declarations. Here a typed, framework-neutral widget emphasizes one scalar and preserves the stock display for other values:

```ts
import type { CatalogExtension } from "@seikika/astro-report/extensions";

export default [{
  apiVersion: 1, id: "acme/lifecycle", target: "field", kind: "Repository", field: "lifecycle",
  mount(element, props) {
    if (typeof props.value !== "string") return false;
    const label = document.createElement("strong");
    label.textContent = props.value;
    element.append(label);
  },
}] satisfies CatalogExtension[];
```

For a component, give its framework the provided element. Register disposal on the host's abort signal and finish the first render synchronously. The three small adapters can be copied independently. The datetime example checks the calendar date and requires an explicit offset, formats using the browser's locale and time zone, and retains the instant in the semantic `time` element. It declines ambiguous values. [Framework adapters](src/adapters.mjs) · [Registrations](src/registration.mjs) · [Datetime formatter](src/datetime.mjs)

## Write a layout

A layout mounts inside an open shadow root and emits real HTML slot elements. The following is a complete minimal declaration. An author can wrap the slots in responsive grids and add a local stylesheet.

```ts
import { catalogRegions, type LayoutExtension } from "@seikika/astro-report/extensions";

export default [{
  apiVersion: 1, id: "acme/repository-layout", target: "layout", kind: "Repository",
  mount(element) {
    for (const name of catalogRegions) {
      const slot = document.createElement("slot");
      slot.name = name;
      element.append(slot);
    }
  },
}] satisfies LayoutExtension[];
```

React JSX creates native slots directly. In Vue and Svelte, a literal framework slot may be compiled into a framework-specific insertion point. The worked layouts explicitly create a DOM element named `slot`. Each includes separate summary and detail grids with one column on narrow screens. The host owns the projected Vue nodes, listeners and navigation. [React layout](src/CatalogGrid.jsx) · [Vue layout](src/CatalogGrid.vue) · [Svelte layout](src/CatalogGrid.svelte) · [Grid stylesheet](src/grid.css)

## V1 contract

| Boundary | Behavior |
| --- | --- |
| Selection and version | Each declaration has `apiVersion: 1`, a lowercase `namespace/name` ID, a target, a case-sensitive kind and a synchronous mount function. Field selectors also require an exact field name. The contract major is independent of npm versions. Changing a required region, prop meaning or mount lifecycle requires a new contract major. Unsupported majors and malformed entries are ignored. All valid entries sharing an ID or selector are disabled. Unrelated registrations still work. Missing local imports fail the build. The host mounts immediately and requests the optional module on entity navigation or when the first field or layout outlet mounts. A direct entity page loads its snapshot and component code in parallel. The live search and catalog listing can render without transferring framework widgets. While the module loads, the standard catalog remains usable. When loading succeeds, the current entity gains its registered components. A module that fails to load leaves the standard view in place. |
| Data | Every mount gets frozen props with `entityId`, `kind`, `locale` and `timeZone`. Field props add `field` and its displayed string, boolean or finite number. Nulls, arrays, objects and redaction markers use the host's renderer. The label, provenance, owner header and relation links retain their existing semantics. Authorization and snapshot selection stay with the host. |
| Projection | Exactly one native slot for each of `context` (live entity tools and campaign/track links), `scores` (report findings), `facts` (fields and relations) and `actions` (link to available actions). Slot names remain case-sensitive and cannot nest inside one another. Each receives a host-owned wrapper, even if its region is empty. The example keeps its visual order consistent with its reading order. |
| Lifecycle and interaction | The live Astro shell and static report mount their Vue app in the browser. The live direct entity route also has a Rust-rendered heading and owner. Catalog components perform a client mount once their selected entity is available. There is no server-rendered widget tree to hydrate. A new entity, changed field value or unmount aborts the old mount. Keep mount synchronous and register cleanup before doing work that could fail. Use component state for local interaction. V1 defines no host command or write event. Ordinary native event and shadow-root composition rules apply. |
| Fallback | An absent or conflicting registration preserves the stock view. Returning `false`, throwing during mount, an empty initial mount or incomplete layout restores the original value or the four regions in their usual order. Layout updates that lose required slots also revert. A failure in one widget leaves other targets usable. Authors handle their own later framework, event and async errors. |
| Styling | Theme variables and inherited properties cross the shadow boundary. Component selectors stay inside their root. The example adopts a constructed stylesheet, which works in the live portal under its existing style policy. Host content remains in light DOM and retains its styles. Framework-emitted global CSS is global. Bundle component CSS explicitly for use inside the shadow tree. |
| Trust | A registration module and its transitive dependencies execute in the page's origin and can inspect the DOM, access browser APIs and make requests as the viewer. Shadow DOM, narrow props and a build-time allowlist provide **no JavaScript sandbox**. Install code with the same review as the host app. Every reader of a static report can already inspect its embedded snapshot. |

V1 covers scalar fields in the catalog facts component, including its use in meta-detail disclosures. Layout replacement applies to the ordinary entity detail body. Federated observations are formatted individually and retain their source labels. Service runtime cards have their own presentation and occupy the facts region for recognized services. The catalog list, outer shell, specialized meta pages, action forms and backend protocols have independent contracts. Package framework code and portable resources into the registration module for offline use. Remote assets, web workers, runtime imports by URL and a marketplace are outside the tested profile. A browser without JavaScript sees the standard server or static document fallback.

## Verify a release candidate and roll it back

Use the same fixture, browser and embedded assets that ship to users. After installing workspace dependencies, run the release rehearsal in a disposable checkout. Set `SEIKIKA_OPENFGA_BIN` to the local OpenFGA executable. A successful rehearsal leaves the standard binary in the checkout.

```sh
pnpm --filter @seikika/astro-report exec playwright install --with-deps chromium
SEIKIKA_TEST_BROWSER=chromium examples/catalog-ui-extensions/release-check.sh
```

Set `SEIKIKA_TEST_BROWSER` to `firefox` or `webkit` to run the same checks after installing that engine. The Chromium executable override applies only to Chromium. A CI job can run the script independently for each engine with a separate checkout per job.

The script first verifies the configured build. It delays the optional asset on both interactive hosts and checks that navigation still works. It compares authorized and redacted field views, tests light and dark themes, and checks a fresh offline export. Then it retains an export, rebuilds without the registration, checks the embedded assets for demo code, and exercises both the restored standard views and the retained interactive report.

The embedded portal serves fingerprinted JavaScript and CSS as publicly cacheable, immutable assets for one year. Treat their contents as distributable, including the reviewed registry. Keep credentials and private entity values in the authorized data path. A rebuild produces a new URL when the module changes. Already downloaded code and exports can remain on recipients’ devices.

To remove a registration in an operator build, rebuild the portal and CLI with `SEIKIKA_UI_EXTENSIONS` unset or the reviewed entry removed. Rebuild hosted Astro pages with the revised integration configuration. Previously distributed single-file reports contain their original code and data. Distribute a new export when recipients need the revised behavior.

[Research and tradeoffs](DESIGN.md) · [Verification record](VERIFICATION.md)

[Data framework comparison](performance/RESEARCH.md) · [Measured results](performance/RESULTS.md) · [Lighthouse release checks](performance/LIGHTHOUSE.md)
