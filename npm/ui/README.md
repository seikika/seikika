# Hosted portal UI

This Astro and Vue app renders the interface that the Seikika server serves.
The portal and the [Astro report integration](../report-ui/README.md) mount the same Vue app.
The portal loads an authorized snapshot from `/v1/views/report?partial=true` and adds live search,
CEL filters, entity refresh, standard decisions, and operations. The partial snapshot keeps local views available while federation
sources load or fail. Views share the displayed snapshot until the user refreshes an entity or
updates to newer data. The server checks permissions when loading that snapshot and for each live
request. When anonymous demo access is configured, `/v1/views/home?public_catalog=true` supplies
the allowlist to the same catalog view. Previous portal paths still open the corresponding report view.

To try the UI with data, follow [Explore a portal](https://seikika.com/start/portal/).
The walkthrough shows a catalog entry, its owner, and its score.

Signed-in users can open **Standard decisions** to review an assigned requirement, file a challenge,
declare rejection for their team, and follow a case through review. Links on rule and entity pages
narrow the list. The current gate, stance and review appear together. Each write uses the signed-in
subject's delegation and the current case head. The history view reveals private reasons and evidence
to the event author and the assignment's stewards and appeal owners. Case participants and adopter delegates can also read the steward's and appeal owner's reasons for their rulings. See the
[standard rebellion playbook](../../docs/design/standard-rebellion.md).

For changes to the app, use the repository's pinned Node and pnpm versions.
Run `pnpm --filter seikika-portal-ui check` from the repository root. Follow
[Build Seikika](https://seikika.com/maintainers/) to rebuild and check the assets
embedded in the Rust server. `pnpm build` generates the Git-ignored
`crates/seikika-api/ui-dist/` directory.

## Choose where the portal loads Mermaid

Run one of these commands at the repository root before building the Rust executable.
The choice applies to the hosted document viewer. HTML and web reports work offline in all three builds.

| Build command | Where the reader gets Mermaid |
| --- | --- |
| `pnpm build` | The executable, including on disconnected networks |
| `SEIKIKA_MERMAID=mirror pnpm build` | A static file on the portal origin |
| `SEIKIKA_MERMAID=jsdelivr pnpm build` | The public jsDelivr npm endpoint |

For a mirror, copy `npm/ui/node_modules/mermaid/dist/mermaid.min.js` unchanged to your
static server. Route `/vendor/mermaid@13.0.0/dist/mermaid.min.js` to that file at the
reverse proxy. Preserve the license notice. Serve this public file with
`Content-Type: text/javascript; charset=utf-8` and `Access-Control-Allow-Origin: *`.
The sandbox has an opaque origin. Keep that header off private routes. On upgrade, deploy
the new versioned path from `crates/seikika-api/ui-dist/diagram.html` before rolling out
the binary. Keep the old file available during rollback.

Enable public delivery only after approving the provider's terms and the disclosure of
visitor IP addresses, request times and browser metadata. The browser requests the pinned
library on the first diagram without a referrer, credentials or diagram source. Both external
builds check the script against the local package's SHA-384 digest. If loading fails, readers
see the source and can reload the page to retry. There is no automatic switch to another host.
Rebuild with `pnpm build` and recompile Rust to restore embedded delivery.

## Check the embedded size

The workspace build reports bytes for all plain and gzip assets, Mermaid, CSS, the initial
gzip scripts and styles, and the offline templates. The embedded total includes both encodings
and the HTML shells. The exported report size counts the expanded HTML and client before data.
The standard CLI reuses the portal's compiled Vue app and CSS. Builds with
`SEIKIKA_UI_EXTENSIONS` keep a separate offline client so extension modules work from a file.
They report sizes without applying the [stock limits](scripts/budget.mjs).
