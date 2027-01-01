# Own pages and components without a build

*Status: built, 2026-12-31 ([D01MB4YQ3Y10T6MCGN50DF3PJBF](../decisions/D01MB4YQ3Y10T6MCGN50DF3PJBF.md)). About the box: how the
portal carries JavaScript that an operator or a package wrote. Top-down work, on the central portal.*

## 1. Conclusion

A portal names a directory of JavaScript in its own files, and the published program serves it. The module
adds pages to the menu and components to entity pages. Nobody builds Seikika for it, and an upgrade of
Seikika is a new image, as it is without components. A package can bring a page in the same way.

```yaml
ui:
  bundles:
    - name: acme
      path: ui                # relative to the file that says it, in a package too
      entry: acme.js
      mounts:
        - {slot: 'page:teams', title: Teams, component: acme/teams, with: {top: 10}}
```

```text
seikika.yaml ─▶ server reads the module's directory ─▶ /ui/bundles/acme/<digest>/acme.js
                                                             │ import(), by a signed-in reader
/v1/views/report {ui: {bundles, pages}} ─▶ menu entries ─▶ mount(element, props, signal)
```

## 2. What is served

| Question | Answer |
|---|---|
| Which files? | Those in the directory of the entry module and below it: scripts, style sheets, images and fonts. Sources, source maps, settings, hidden files, `node_modules` and links that lead elsewhere are left out |
| Who gets them? | Whoever is signed in to the portal. A guest of a public catalog gets the built-in views alone |
| How are they cached? | The address holds a digest of the content, so a browser keeps a file forever and a change gets a new address |
| When are they read? | When the server first needs them. In development sign-in the server looks again on each request, so an author saves and reloads |
| How large? | At most 32 MiB and 2,000 files for each bundle, because the server keeps them in memory |
| What if one is broken? | `seikika validate` finds a missing path. The server leaves out a bundle it cannot read and logs why. A module that fails in the browser stops no other, and its page says that it could not be opened |

The server refuses a bundle whose directory also holds the portal's manifest, since everything beside the
entry is published.

## 3. The contract

The module's default export is an array of declarations, the same as for components compiled into the
program ([entity-pages.md](./entity-pages.md) §2). Version 2 has one more target:

| `target` | Placed by | Mounts into |
|---|---|---|
| `field`, `layout` (version 1), `page` | Its own `kind` | A shadow root on an entity's page |
| `block` | A `display` section that names its id | A shadow root on an entity's page |
| `portal-page` | A `page:<name>` mount that names its id | The document, at `#page/<name>` |

A page mounts in the document itself, so headings, tables and fields look as they do on the portal's other
pages without a style sheet. It gets `name`, `title`, `with` (the mount's settings), `query` and
`setQuery` (what the address carries), `locale`, `timeZone`, `num` and `fetch`, which asks the portal as
the reader. The types are in `npm/report-ui/src/extensions/contract.ts`.

### What is promised

`ui.bundles`, the `page:<name>` slot and the `portal-page` target are a **preview**: they can change in a minor
release, and its changelog says so.

| Part | An author may depend on |
|---|---|
| The declarations and properties in `contract.ts` | Yes, as a preview |
| The address `#page/<name>?key=value` | Yes, as a preview: people keep links to it |
| Styles | The classes `sk-button` and `sk-badge`, and the variables `--fg`, `--muted`, `--card`, `--line` and `--accent` |
| The portal's elements around the page, its other classes, and how plain headings, tables and fields look | No |
| The text that `num` returns | No. It is for people to read, and its form can change |
| The addresses under `/ui/bundles/`, and `ui` in `GET /v1/views/report` | No. They are between the server and the portal's own pages |

The slots `action:<name>` and `entity-tab:<Kind>`, and `framework`, are deprecated. They are accepted because
0.20 accepted them, and do nothing. `validate` warns about the slots.

For the same reason `validate` gives warnings (`ui.left-out`), and no errors, for an entry that is no script
below the bundle's path, and for a page without a title or component or with a name that is taken. The portal
leaves them out.

## 4. Trust

A bundle is code of the portal, and there is no sandbox. Whoever writes its files must be as trusted as whoever
runs the portal. Adding one, or a package that has one, is a decision like adding a plugin to Backstage.

| Question | Answer |
|---|---|
| Whose session does it run in? | That of each signed-in reader. The portal loads all bundles together, when a reader first opens an entity's page or a page of an operator's own. So a bundle also runs for administrators and approvers who never open its page |
| What can it read? | What that reader can. The server checks each request as it does for the portal's own pages |
| What can it change? | What that reader can. It can start an action or approve one in an approver's browser, so two-person approval does not protect against a bundle |
| Can it copy the session? | No. Scripts cannot read the sign-in cookie |
| Can it send data elsewhere? | Yes. The page's security policy blocks `fetch`, images, frames, forms and scripts of other sites. No policy can block a new window or a link to another site |
| Can it change the rest of the page? | Yes. A page of an operator's own mounts in the portal's document, so it can imitate or cover the portal's controls. A shadow root keeps styles apart and is no protection |
| What may a package bring? | Files in the package's own directory, but for hidden ones. The page of a package that names others is left out, with a warning |
| Who gets the files? | Signed-in readers. With development sign-in, whoever reaches the server, because they can name any user there. The server starts that way only on the loopback address, unless `SEIKIKA_ALLOW_DEV_AUTH_OFF_LOOPBACK` is set |
| Why not load each when it is needed? | A component says in its own code which kinds it draws, so the portal has to load a bundle to know. It would not contain a hostile bundle either, which could ask for every kind |
| And a package that was downloaded? | Its pages load only with a current pin in `seikika.lock`, which `seikika install` writes. Without one they are left out, with a warning |

An address can carry any `query`, and anyone can send a reader a link. A page treats it as text a stranger wrote.

What a mount has under `with` reaches every signed-in reader, so it holds no secret.

## 5. Limits

- A report file or a report site shows the standard view. To have components there, compile them in
  ([the worked example](../../examples/catalog-ui-extensions/README.md)).
- While instances of two versions run beside each other, a page of one can ask the other for a file that it
  does not have. The reader sees the standard view until they reload.
- A page that the operator names `costs` and one from a package with that name conflict. The portal shows the first, and `validate` warns.
- A guest of a public catalog sees no own components.

## 6. Packages that use it

[`cloud-costs`](../../packages/tools/cloud-costs/README.md) shows what each team's components cost, and
[`links`](../../packages/tools/links/README.md) is a page of links that settings fill.
[`examples/portal-pages`](../../examples/portal-pages/README.md) has both, beside a page and a block of its own.

## 7. Evidence

`only_what_a_browser_loads_is_served_and_only_to_a_reader`,
`a_changed_file_gets_a_new_address_only_while_developing` and
`a_bundle_without_its_module_or_beside_the_manifest_is_refused_with_the_reason` and
`a_page_that_cannot_be_named_drawn_or_told_apart_is_not_in_the_menu` in
`crates/seikika-api/src/bundles.rs`; `ui-from-an-older-release.yaml` in `crates/seikika-model/tests/passing/`; `bundles_of_several_files_add_up_and_start_where_they_are_declared` in
`crates/seikika-model/src/load.rs`; `npm/ui/scripts/bundles.test.mjs`; and `mise run acceptance:ui-bundles`,
which reads the example in a browser. [The first run](../research-log/2026-12-31-own-pages-with-the-published-program.md)

## Sources

- [contract.ts](../../npm/report-ui/src/extensions/contract.ts): the types of the contract.
- [entity-pages.md](./entity-pages.md) and [frontend.md](./frontend.md): the components that came before, their packaging and trust.
- [Frontend system plugins](https://github.com/backstage/backstage/tree/master/docs/frontend-system) of Backstage: pages, navigation
  items and cards, built into the app.
