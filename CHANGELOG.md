# Changelog

## Unreleased

## 0.23.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Keep your existing Seikika installation for the quickstart, local checks and hosting. Agents that only need remote commands, SQL and the stdio MCP bridge can build a smaller client with `--no-default-features --features client`. Use `seikika --version` to identify the client and `seikika sql --engines` to check for DataFusion.
- `seikika.lock` pins packages in a new format
  
  - A package pin now starts with `v2:sha256:` and covers each file's name and content separately. The old format let someone who serves a package, such as a mirror, rearrange its files without changing the pin.
  - **Renew your pins:** upgrade the CLI everywhere, run `seikika install` once without `--frozen`, and commit `seikika.lock`. Old pins still work and print a warning. A later release will refuse them with `--frozen`.
  - `seikika doctor` lists packages that still have an old pin.
  - A package that holds symbolic links, or file names that some systems cannot store, can no longer be pinned.
  - Git no longer converts line endings in a package. If you pinned one on Windows and `install` now reports a mismatch, delete its entry from `seikika.lock` and its cache directory, and install again.
  - A `seikika.lock` in a format that this version does not know is an error.
- The portal and offline reports share one compiled client in standard builds. The Astro report loads its theme once. Mermaid remains embedded by default. Portal builders can set `SEIKIKA_MERMAID` to `mirror` or `jsdelivr` during `pnpm build` to serve the pinned diagram library separately.
- The standard CLI now runs SQL with bundled SQLite. For 0.22 DataFusion behavior, build with `--features datafusion-engine` and select `--engine datafusion`. Run `seikika sql --engines` to inspect the installation. The lightweight build runs queries and replay without the portal. Trusted executable adapters can evaluate physical tables with `--engine process`.
  
  Run a SQL standard from a YAML file with `seikika sql --checks FILE`. Declare the expected subjects separately from the rules, inspect their source requirements with `--explain` and replay all decisions from a single private capture. External sources now reject more explicit failure and pagination signals.
  
  The DX fitting now verifies the database certificate and hostname by default. If your connection URL omits `sslmode`, use the hostname on the certificate and set `sslrootcert` to your private CA file when needed. Explicit TLS modes still take precedence.

### Patch Changes

- Coding agents such as Claude Code can connect to a portal that sets no title or no agent instructions, which includes one that `seikika init` just created.
- On the Backstage surface, entities whose IDs lead to the same Backstage reference, such as `component:acme/pay+api` and `component:acme/pay-api`, each get a reference with their own ending. The reference without an ending then answers `404`. So adding an entity with a similar ID can end a reference that a client has stored, and nothing reports it yet. Before, the first ID in alphabetical order had it. With `deployment`, a reference that several entities claim as theirs in that Backstage names none of them either. If you store references to such entities, look them up once after the upgrade. Every other reference stays the same.
- A kind follows the permission model's type of the same name, such as `component` for `Component`. When an item of that kind gets an ID with another prefix, such as `cmp:web`, the portal hides the item. Administrators read which IDs to correct under **Operations**, and may still see such an ID in a field of another item. A mapping can choose another type that the model restricts by writing its prefix, such as `'api:' + record.name`. A prefix that comes from a record or an alias table doesn't count as chosen.
- The server runs a federated child's actions in its own clone, fetched from the URL in `federation.children`. A child without a Git URL runs in place only inside the portal's directory or a directory that the manifest gives the federation connector. Any other connector that asks for a directory under `federation` or `run-clones` in the state directory does not start, and its status says why. If you keep local child portals elsewhere, add their directory to the federation connector's configuration or list them by Git URL.

## 0.22.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Run read-only SQL checks over Git, catalog data, live providers and child
  portals with `seikika sql`. Join results from an existing query tool using
  `--source`. Capture evidence for offline replay, run several checks with
  `--batch` and emit timing and read counts with `--metrics`.

## 0.21.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- An administrator can accept a removal that the portal holds back. When a read leaves out 90% or more of a kind, the portal keeps the records, as before. `seikika connector resync CONNECTOR --kind KIND` reads the kind again and says how many are kept, and `--accept-removals COUNT` removes up to that many. `GET /v1/connectors` lists held removals under `held_removals`, and `POST /v1/connectors/{name}/resync` is the same for scripts. `/metrics` counts them in `seikika_connector_held_removals`, **Operations** has a button to accept them, and `ops/alerts` has a rule for it, `SeikikaRemovalsHeld`.
- The GitHub connector runs Backstage software templates from their own repository, unchanged: conditional forms, Nunjucks skeletons, the built-in file steps and the GitHub steps. A preview lists every change first. Templates can also live in GitLab, and their steps can change GitLab, Gitea, Argo CD and Kubernetes once you give the connector access. `seikika template import` writes the portal's settings for them and lists what each one needs.
  
  When the server refuses a connector's messages, its log now says why.
  
  In an action's form, a typed name that only one entity has becomes that entity.
- A campaign with `reminders` tells the owners of what falls short, at its start and on days before its end. Each owner gets one message, which says what is still to do when it is read.
- Check catalog files before a merge
  
  - `seikika catalog check` fails a change to Backstage catalog files that would remove an entity, keep one from changing, or give one to somebody by mistake. It names the file and the reason. In a pull request on GitHub or a merge request on GitLab it needs no options, and `actions/catalog-check` runs it in one step.
  - To remove an entity on purpose, a commit message names it: `Catalog-Removes: component:default/pay`.
  - With `--url` and `--token` it asks a running portal whether another repository has the entity already and whether the owner exists.
  - An entry in a catalog file without a `kind` makes the read incomplete, as a misspelled one does.
- The git-files connector reads catalog files and documents from GitLab, Azure DevOps and Bitbucket.
  
  - `host` chooses `gitlab`, `azure-devops`, `bitbucket-cloud` or `bitbucket-data-center`. Entities and IDs equal those of local checkouts. `url` names your own server.
  - A read asks for the newest commit of each repository, then only for the files of repositories that have a new one. It waits when the host limits requests.
  - A refused token, or an empty list of repositories, fails the read, and the portal keeps what it has.
  - `repos`, `skipRepos`, `groups`, `projects` and `skipForks` choose repositories. Archived ones are left out.
- Run `seikika test --mutations` to see which scorecard edits your portal assertions catch. Add `--format json` for rule IDs, replacements and witnesses.
  
  Rust callers can use `seikika_expr::mutation::generate` to test Boolean CEL predicates with deterministic inversions, condition deletions and integer boundary edits.
- An action's form can show fields only under a condition (`allOf` with `if`, `then` and `else`), group them with `x-seikika-sections`, label choices with `enumNames` and suggest entities with `x-seikika-entities`. Lists of choices are checkboxes, lists of text take one entry on each line, and a nested object is a group of fields. `seikika run` and MCP say when an input applies.
  
  A run shows the `links` and `text` of its outputs as results.
- A shared server on Linux 6.2 or later now keeps its own files from the connectors in its image. A connector cannot read the state directory, or change the portal, the package cache or the user's Git and SSH settings. Each gets a temporary directory of its own. A directory that your manifest names for a connector stays open to it, with one exception: it cannot add files directly to a directory that also holds the state directory. If a Port connector's `journalDir` is such a directory, use one beside the state directory and move the journal's files there before you upgrade. `SEIKIKA_CONNECTOR_FILES=open` turns this off, and `dev` mode does not have it.
- `/metrics` has `seikika_connector_never_read`, which is 1 until a first read of a kind has ended, and `ops/alerts` has a rule for it. A connector that does not start, for example because a secret is missing, showed in no metric.
  
  The server's log says when `records` lists a kind that the connector does not offer to read, such as a misspelled one.
- A Helm chart installs a portal on Kubernetes: `oci://ghcr.io/seikika/charts/seikika`, with the same version as the image. It runs several instances under the `restricted` Pod Security Standard, reads its credentials from a Secret that you own, and has options for an Ingress, an HTTPRoute, a NetworkPolicy, autoscaling and a ServiceMonitor. A new guide takes you from installation to removal, and `examples/linux-host` does the same for one Linux host with systemd and HTTPS.
- More faults are met before they reach people.
  
  - When a remote connector's process ends, its successor reads the kinds without a `freshness` policy again, as a built-in connector's does.
  - An approval waits for the action's connector (HTTP 503) also when the connector was away at the request, so nobody approves effects that no one has seen.
  - A repository template refuses the names `.github`, `.github-private` and `ORGANIZATION.github.io`, which GitHub uses for the whole organization.
  - The log says once when the identity provider does not state whether it verified an email.
  - The git-files connector skips a `catalog-info.yaml` that links to a file outside its checkout.
- An operator can let a group read a restricted field, or the level or details of a scorecard, without making its members administrators. Name the group and the parts under `authz.readers` in the manifest. The members read those parts of the entities they may already view, and nothing else changes for them or for anyone else.
- See which rule changes your package tests catch
  
  - `seikika test --mutations` now replays matching rules in the included package's own test portal. Its fixtures stay separate from yours.
  - With `--format json`, compare the `portal` and `package` results for each edit. An `example` shows a fixture whose rule outcome changed without a failing assertion. Use it to decide which expectation to add.
- `display.pages` in the portal's manifest places sections on the page of any kind, also one that a package defines. A component receives `fetch`, which asks the portal as the signed-in reader, and a block receives `hide`. `GET /v1/entities/{id}` says whether the caller may see what is kept for the entity's owners, and a surface learns the scope of a limited token. A surface may accept requests of up to 64 MiB with `maxRequestMiB`. A page of documentation shows its front matter, and a decision's status and date stand beside it in the list. An announcement stays the banner when more than 100 unread notifications came after it.
- `seikika plan PATH --remote URL` shows what a changed manifest does to the records of a running portal. The portal computes the difference and returns only that. It needs an administrator, because the difference can name anything in the catalog. `POST /v1/plans` is the same for scripts. The Markdown output of `seikika plan` now lists the entities that are added and removed, and stops each list after 100 lines.
- An edited `seikika.yaml` or access model goes live when you restart a portal with a database. Before, the portal served nothing until `SEIKIKA_REPLACES_POLICY` named the policy it replaced.
  
  - A policy that this database served before still needs that setting. An old instance that restarts during a rollout cannot take the portal back, and going back stays a deliberate step.
  - `SEIKIKA_POLICY_CHANGES=approved` keeps the approval for every change.
- A portal with Postgres remembers what each entity scored, by day. Scorecard and campaign pages draw it over time, an entity's page lists what changed, and `GET /v1/scorecards/{name}/history`, `/v1/campaigns/{name}/history`, `/v1/entities/{id}/history` and the MCP tool `result_history` answer it. `history: {days: 400}` in the manifest sets how long results are kept; 0 records nothing.
- Seikika says so when something you configured has no effect:
  
  - A mapping that sets a field whose `sources` do not list the connector reports `map.unlisted-source`. Records of one connector that give one entity different values report `map.same-id`. Both appear in `seikika test`, on the operator page and in the server's log.
  - `seikika validate` warns about settings that nothing reads yet: `ui.bundles`, `writeBack`, `mcp.promote` and `x-seikika-widget` (`setting.no-effect`).
  - `seikika test` says when a portal lists no tests, and fails when the files it lists hold none. It runs a `command` action only in a case that says `runCommand: true`. Tests of `change` actions now work in a shallow clone, as CI makes.
  - `seikika refresh` and the `refresh_entity` tool fail when a connector could not read the entity, and print its reason.
  
  The portal shows **Refresh** only for an entity that a connector can read again, and an entity's page says when the last read of its source failed or left something out. Every refusal under `/v1` is a problem document. A request that Seikika cannot check permissions for is answered with 503, also for administrators.
  
  A surface's relative `package` starts at the file that declares it. A mail or webhook channel starts with the portal and no longer misses what is sent in its first seconds. A failed connection to the mail server names its cause.
- The SCIM connector works with Microsoft Entra ID and Okta: it accepts PATCH, looks people and groups up, supports nested groups, and keeps its state in the portal, so a restart loses nothing. After an upgrade, provision everyone again and start the connector once with `--remove-unprovisioned`. `SEIKIKA_SUBJECT_EXTERNAL_ID` matches a sign-in by an ID that never changes. A remote connector can keep a memory at the portal and store a batch only if what it read has not changed. No real tenant has been tried yet.
- `seikika connector records --strict` exits with 1 when the connector logs an error, so a CI job can check catalog files in one line. The Git files connector logs one when a mistake in a file leaves something out.
- A personal access token now belongs to a person. It stops when they leave the catalog, works again when the same person returns, and does not pass to somebody new with the same login. Tokens named after programs keep working. Before you upgrade, revoke the tokens of people who have already left.
- The tool packages read more of the annotations that Backstage's plugins read: several Jenkins jobs, an Argo CD label, Jira components, labels and queries, single Azure pipelines, a Sentry organization and several Grafana labels. A package can be included once for each server of its tool. GitHub shows the runs of the default branch beside the latest ones. The new `tech-insights` package reads the facts of Backstage's Tech Insights, so a scorecard can check them. The Backstage package shows workloads on resources too. A technology's page lists how its advice changed. Expressions in a manifest have `split`, `join`, `trim`, `replace` and `substring`. A further request of the `http` connector can read every page.
- `seikika verify PATH --url URL` checks a deployed portal. It must be ready, refuse callers without a credential, run the manifest and access model of `PATH`, hold a catalog, read its sources and answer agents. The command tries again for up to 60 seconds and exits with 1 when a check still fails, so a deployment script can go back.
- Portal pages say what went wrong where readers of the guides had to look in the server's log.
  
  - A portal that accepts access tokens only says so in a browser. It no longer shows a sign-in link that leads back to the same page. Its `401` answers carry `sign_in: null`.
  - Operations names each connector that could not be started and the last line it printed. `GET /v1/views/ops` has it as `not_started`.
  - An approval that either of two people can give reads "Ann or Platform" instead of `user:ann|group:platform`.
  - A withheld part of a page without an owner reads "Visible to its owners and portal admins".
  - A finding's page is titled in words and opens with the reviewer's reason and suggestion. The next steps on an entity's page link to its findings.
  - Search says what a kind is, and shows the id, when results share a name. Home shows no repository level while sources are being read.
  - Back in Documentation returns to the link that was followed, also after a link under "On this page".
  - A page opened while the portal starts says so and fills in by itself. Home counts connectors that did not start, and they no longer keep the portal "still reading".

### Patch Changes

- A portal with PostgreSQL loses fewer results of actions:
  
  - When the database connection breaks while an action runs, such as during a restart of the database, the portal stores the result once the database answers, for up to ten minutes. Before, the run was marked as interrupted although the action had finished.
  - An action whose output contains a NUL character no longer stays in the state `running`.
  - Many approvals or runs at the same time wait for each other for up to 5 seconds. Before, some of them got HTTP 503 at once.
  - An instance starts while a backup reads the database. Before, the start failed until the backup was done.
- Portals that read Backstage catalog files:
  
  - Each entity names its file in `backstage.io/managed-by-location`.
  - A `Location` that names a missing file, or nothing at all, makes the read incomplete, so the alert fires. What its repository declared before stays, as in Backstage. It was removed with only a line in the log, and another repository could take it.
  - When one file declares an entity twice, the last one counts, as in Backstage. It was the first.
  - A broken `Location` no longer holds up edits of the files it names, or the removal of people whose files are there.
  - Which repository holds an entity is kept over an upgrade and over a change of the connector's settings. A connector gets its earlier cursor as `previous_state` in `welcome`.
- The git-files connector no longer deletes entities because of a slip in a file:
  
  - With `backstage`, a misspelled or missing `kind`, a name that is not valid, and a `Location` pattern that cannot be followed keep what the file declared before. The read counts as incomplete until the file is repaired.
  - Without `backstage`, a file that is not valid YAML keeps every record of its kinds. Before, its records were deleted and nothing was reported.
  - A broken catalog file keeps the documents of its entities.
  - With `backstage`, an entity that is declared twice and a kind that is misspelled from the start also make the read incomplete. They were only in the log. Both alert until the file is corrected.
  - With `backstage` and `root`, the entities and documents of a checkout whose directory disappears stay, and the read counts as incomplete. An empty directory with its name removes them.
  - With `splitKinds`, an entry without a `kind` or a name, or with a kind that looks like a misspelled one, or a file cut down to a single word, keeps every record of its kinds and makes the read incomplete.
  - A page that cannot be read, and a documentation folder that the host lists only in part, keep all documents. In a GitHub repository with too many files, a documentation folder and the folder of a `Location` pattern are now listed by themselves, so their files are read.
- The preview of a `change` action names the repository that gets the commit, so an approver sees where it goes. A remote's HTTP address is shown and stored without a user name, which can be a token.
- An error that a connector reports is cleared of the values it hides before it is shortened.
- A template's pull request in the GitHub connector deletes the files it says it deletes, also in a repository whose files GitHub lists only in part.
- Entity pages now request only live controls, restricted scorecard notices and assignment visibility. The default entity view still returns the full page.
- Withhold ownership when repositories claim different owners for the same entity. Once the conflict clears, CODEOWNERS verification resumes.
- When GitHub refuses one repository, such as one that it has blocked, the GitHub connector reads the others, names the refused one in the result of the read, and removes nothing. Before, the whole read failed.
- When the GitLab connector refreshes a single project or group, it reports only what a full read would. An archived project, or a project or group outside the configured group, is reported as not found. Capital letters in the configured `group` no longer matter.
- A portal goes on in more situations:
  
  - When an instance stops in the middle of a database transaction, PostgreSQL ends the transaction after 10 seconds, and another instance takes over. Before, the other instance waited for as long as the first one stood still. A shorter `idle_in_transaction_session_timeout` that you set stays.
  - Without PostgreSQL, one name that OpenFGA cannot hold, such as `owner: Team Payments`, no longer stops every read. The portal leaves that permission out and logs it. If the access model excludes people with `but not`, the portal still stops, because a missing permission could then give access.
  - A read that takes longer than the time between two catalog changes now ends with HTTP 503 after three tries. `GET /v1/commands/{id}?wait=` is not repeated when the catalog changes.
  - A client that takes nothing of its answer for 60 seconds is disconnected.
  - Long documentation pages take less memory while the portal prepares the search.
  - An action form keeps what you filled in, and the answer to a request that is on its way, when new portal data arrives.
  - The Rust connector library's `push` sends a large batch in several requests, so it no longer goes over the portal's size limit.
  - Removing old history no longer holds up new data, and it finishes when the database limits how long a statement may take.
- The signed-in portal now batches compatible reads through `POST /v1/graphql`. If your proxy restricts HTTP methods, allow this path before rolling out the new portal. Existing REST clients can keep using the same URLs.
- The policy that `seikika init` writes lets the members of a group see its owner-only fields. `seikika doctor` checks that the program of each surface is there, and a warning about a missing secret no longer calls a surface a connector.
- The HTTP connector no longer takes a part of a list for the whole, which would remove the other records:
  
  - A page whose items `items` all leaves out is not the last page.
  - A full read fails when the answer has a `Link` to a next page and the kind sets no `next`.
- `seikika init --from-catalog` creates a portal when no repository defines groups or users, and says that people can sign in once you add them. Before, it stopped. When it asks for `--org-from`, it lists the repositories with the most people first.
- `seikika install` and the files it uses:
  
  - A `seikika.lock` that cannot be read, such as one with merge conflict markers, is an error. Before, it counted as empty: `install` replaced every pin, and other commands checked none.
  - `install --frozen` fails when a connector that the lock pins cannot be fetched. Before, this was a warning.
  - An interrupted `install` no longer leaves an empty directory that later runs take for the package.
  - The commands that `init` and `serve --detach` print work for a path with a space.
  - `init --from-catalog --name true` writes a valid portal.
  - `connector test` and `report` no longer print the value of a field that has the wrong type.
  - `serve --help` no longer prints the value of `SEIKIKA_STORE_COMMAND`.
- Run independent rule probes concurrently. The stable local launcher reuses Open Code Review file selection between reports and assessments, rescanning edited files.
- `SEIKIKA_METRICS_PROMETHEUS=false` turns `GET /metrics` off, and the path answers 404. Until now the variable was read and had no effect.
- When several connectors fail, `seikika report`, `assess brief` and other commands that run them name all of them at once, with the `--skip` list that leaves them out.
- Names where codes stood
  
  - Home calls its results "Results", and the link to the rule that fails most says which scorecard it belongs to.
  - Operations names what a failed read affects as the catalog does, and links each connector. It no longer says that there are no problems before every source was counted.
  - A request that waits for an approval says who asked and what it is about, in Notifications too.
  - Catalog cards write the level of each member beside it. It was only a color.
  - `useGridView` returns `changed`, and "Reset columns" shows only then.
  - "Skip to search" is the second stop of the Tab key.
  - A form for several templates starts with the one that has its name, and calls them by name.
  - The skip links can be seen. The header covered them.
  - In a portal without standards, the first link that is followed from Home moves the focus to the new page's heading. It was lost, so a keyboard or screen reader started over at the top.
  - "Create and request" lists the actions with what each one does. An action has a page of its own with three steps: fill in, review, follow. The review shows every answer, and "Change answers" goes back to the form.
  - Search suggestions start with components, say what each one does, and hold at most three of one kind while other kinds match. The number of suggestions is spoken. Results can be narrowed to one kind.
  - Search no longer names an owner for a team or a person that has none.
  - Enter on a section of the menu that is already open goes into the page.
  - Back in Search keeps the kind that the results were narrowed to, and in Notifications the item that was opened. A page that links twice to the same address gets the focus on the link that was used.
  - A review that nobody has done yet says "Not assessed" in the list of checks. It said "Failed" there and "awaiting review" below.
  - The results name the scorecards that have no results yet and say what is left out of the count. An entity's page keeps them apart from scorecards that do not cover it, which are now "Not in scope" everywhere.
  - Refreshing an entity says what happened in place of a snapshot number, and "Review assigned standards" shows only where there is something to decide.
  - `@seikika/ui/entity` exports `kindWords`, which says a kind's name the way every page does.
  - Home, the check map and the standards pages no longer count a review that nobody has done as a failure. It is "Not assessed" on every page.
  - Everything in the catalog is an "entity" on Home and in the check map, which also said "item".
- A portal that reads its Backstage catalog files for the first time shows every entry it can read, also while a file is broken or a `Location` names a missing one. It showed only the entries of that file's own repository. If the repaired file declares an entity that another repository has declared meanwhile, neither gets it. `welcome` tells a connector with `new` that the portal has never held a record of it.
- Notifications outside the portal:
  
  - A receiver that does not answer no longer delays the messages of other channels.
  - A message that its sender withdraws after it was sent still counts for the hourly limit and in the operator's counts.
- `seikika install` and the server image use OpenFGA 1.23.1 instead of 1.22.1. It fixes [CVE-2026-137181](https://github.com/openfga/openfga/security/advisories/GHSA-637h-v79h-mvqf): when a permission check ran out of time, OpenFGA could give a wrong answer for a model that uses `and`, `or` or `but not`. If you set `SEIKIKA_OPENFGA_BIN` or have your own `openfga` on `PATH`, update that program yourself. The database needs no migration.
- Two questions get an answer in one call, from `seikika` and over MCP:
  
  - `owner` and `owner_of` name the owner of an entity whose kind has no evidence from `CODEOWNERS` files. Before, they answered 404.
  - `graph` on a person lists the teams that have them as a member.
- `licenseHasContent` is false for a license file that is only a placeholder: a stray letter, a note such as "TODO: add a license", or the MIT template with `[year] [fullname]` still in it. Up to 0.20, any text that was not blank counted. A repository with such a file loses `has-license` in the starter portal until its terms are in the file.
- Some mistakes are now said where and when you make them:
  
  - `seikika serve --detach` says at once that a policy needs an approval, not after 60 seconds.
  - `seikika serve --stop` stops a portal whose manifest is not valid. It only reads the portal's name.
  - A mistake in what `kindExtensions` adds to a kind names the file and place of the extension. Before, it could name the package that owns the kind.
  - `seikika init --from-catalog` lists the catalog files in folders that the portal does not read. `--also-path` adds a path or a pattern.
  - The git-files connector logs which repositories have none of the files in `paths`.
- The portal's own git — fetching publication sources, preparing change worktrees, committing, and syncing federated clones — now pins `core.hooksPath` and `core.fsmonitor` to fixed values, passed as command-line options that hold even over a repository's own `.git/config`. The rest of the operator's git configuration, such as credentials, proxies and URL rewrites, is unchanged.
- A health probe that succeeds is now logged and traced at debug level, because Kubernetes asks every second. `/healthz` and `/readyz` are still measured in `/metrics`, and a failed probe is still logged. Set `RUST_LOG=info,seikika_api::http_trace=debug` to see every probe. A portal without a database that cannot write its state directory now says which directory, and that `SEIKIKA_STATE_DIR` changes it.
- While a changed configuration takes over, the portal's pages and the `seikika` command ask again instead of showing an error. An instance that still has the old configuration stops answering for a moment.
- Refresh on an entity page keeps the keyboard focus. The button no longer disappears while the newer details load.
- `seikika refresh` and the `refresh_entity` tool no longer say `no field changed` when the connector has not finished, its status cannot be read, or the portal does not show the new data yet. They wait up to 45 seconds for all connectors together. Then they say `still refreshing`, `outcome unknown` or `read again, but not visible yet`, and fail. A read that a connector completes only in part fails too.
- A refresh that a connector calls `succeeded` without answering for every record that it was asked for now ends as `partial`, or as `failed` if it answered for none, and `seikika refresh` fails. Before, it said `no field changed` and passed. A connector answers with the record, a deletion or `not_found`.
- Reading one tool panel now evaluates only that panel's selection rule. A team panel looks through owned entities only when the team has no panel of its own for that rule.
- The portal stores what an action's executor returned as soon as it finishes, so the number of a filed request shows while its effect is checked and is kept if the server stops. A server that stops leaves the check to the next one instead of waiting for it. The log has what a failed command wrote to standard error, and says when a permission rule fails.
- When you sign out, or sign in as someone else, the portal's other tabs load again at once. Before, they went on showing what the first person could see until they were loaded again.
- - Programs that share one token can send more short searches and lists at once. Before, the portal answered some of 40 with HTTP 429.
  - The Backstage connector reads the catalog again when a proxy in front of Backstage refuses `POST` requests. It then does not name the APIs that Backstage does not have, and logs why.
  - A link such as `#catalog/constructor` shows that the page does not exist. Before, the page stayed blank.
- A slow disk or a secret store that does not answer holds up a stopping server far less.
  
  - After its last answers a stopping server waits at most 2 seconds for work that is held up, says so in its log and exits. It used to wait until that work ended, so `seikika serve --stop` could give up with "is still running 20s after SIGTERM".
  - It ends the command of an action that runs longer than `SEIKIKA_SHUTDOWN_GRACE_SECONDS`, as the operator guide says. It used to wait for the command, for up to 10 minutes. It starts no further push or child portal's run, but one that is under way can still finish.
  - Secrets for connectors, surfaces and notifications are looked up in the background. A slow secret store could keep a server from answering requests and from noticing that it was told to stop.
- `seikika connector test --all` also starts each surface of the portal with its `config` and reports what the program says when it refuses it. Until now a misspelled key showed only in the log of a running portal, and the Port surface did not name the key. `seikika doctor` looks for a surface's program where `seikika serve` does, relative to the file that declares it.
- The Rust crate `seikika-telemetry` no longer exposes types of the `prometheus` crate. The functions of `catalog` that returned an instrument are gone: record values with the `record_*` and `set_*` functions and read them with `metrics_text`. `TelemetryError::Prometheus` now holds the message.
- `brokenLinks` also finds a missing file behind a Markdown link with a title (`[a](b.md "Title")`), with angle brackets around the target, or with spaces inside the parentheses. Up to now such links were skipped, so a repository can get new findings. Links to names with parentheses or percent escapes (`my%20page.md`) are no longer reported when the file exists.
- The Git files connector no longer takes a file or directory that it is not allowed to read for one that is gone. It reports the problem and removes nothing until it can read it.

## 0.20.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- A portal administrator can announce something to everyone, on the notifications page or with `POST /v1/announcements`. It is a banner on each page until the reader dismisses it or its time ends, and it stays in the inbox. The page of a Group or User also lists what it owns when the catalog came from Backstage.
- A shared portal that approves its child portals' actions needs `federation.signingKey`, the name of an environment variable that holds its signing key. It no longer keeps a key of its own in its state directory. If yours did, create a new key with `openssl rand -hex 32`, replace the old one in each child's `federation.acceptApprovalsFrom`, and delete `served/<portal>/signing-key` from the state directory. Until then the portal serves as before, and children's actions that need its approval stay blocked. `seikika run` in a checkout and a server in `dev` mode are unchanged.
  
  On Linux, Seikika passes settings to OpenFGA in memory when it can create and reopen an anonymous file. Otherwise it uses a private temporary file. Each start of OpenFGA gets its own key, and the server checks that it reached OpenFGA before it uses that key.
- Check adjacent integer decisions in rule fixtures and reconcile expected subjects with tracked paths. Repository onboarding now requires both checks for Gold. Update the CLI alongside the packages to supply assurance evidence.
- The Backstage-compatible API can answer as the Backstage it replaces. Set `deployment` on the `backstage` surface: entities keep the references they have in that Backstage, in every namespace and for people, and `spec` spells references as the descriptor does. Annotations, links, labels, custom metadata, extra `spec` fields and API definitions are served where Backstage has them. A page of `by-query` without a limit has 200 entities, as in Backstage, and `GET /locations` returns an empty list. A component keeps its relation to an API that Backstage names and could not load, so a client that asks who uses that API gets the same answer.
  
  The Backstage package keeps the whole descriptor of every entity under `backstage`, except the annotations and labels of people. A domain has `subdomainOf`, and an API can depend on something. Two accounts with one email stay one person, whom both references find, and the log names them.
  
  A personal access token with the `read` scope can use surfaces. Before, it got HTTP 403 there.
- A portal can read Backstage catalog files with no Backstage running, groups and users included.
  
  - The git-files connector's `backstage` setting sends the records the Backstage connector sends, so the Backstage package maps them and entity ids stay the same. It resolves short references, and follows path patterns and `Location` entities within a repository.
  - Groups and users are read only from the repositories `backstage.orgFrom` names. While the connector retains its state, a competing declaration cannot displace the original repository.
  - When a catalog file breaks, the connector keeps its last good records if available. Other known entries continue to update. A key written twice is such an error, because a missing `---` between two entities reads that way. The log and `failed_reads` in `GET /v1/connectors` name the file. An error in a file that had groups or users, or that names other files, keeps all groups and users as they were. With Postgres, an ordinary restart preserves that state.
  - **Before upgrading or changing connector settings, repair broken catalog files and resolve duplicate declarations.** These changes and restarts without Postgres can clear the saved history. The portal defers new entries that might conflict with an unreadable file in another repository. When two repositories still claim an entity and no prior holder is known, it chooses neither. Check owners and access before reopening the portal.
  - `splitKinds` logs the kinds it leaves out.
  - `seikika connector records` names a rejected record, the field and the fix, and prints the connector's warnings. The server logs a connector's warnings and errors at their level.
  - `seikika serve` says to create the database when it does not exist.
- A shared portal can sign people in from the browser with an OpenID Connect provider, without an access proxy. Set `SEIKIKA_OIDC_CLIENT_ID` and `SEIKIKA_PUBLIC_URL` with `SEIKIKA_AUTH_MODE=oidc`. Sessions are kept on the server, so signing out ends them on every replica.
  
  Action lists, action previews and entity refreshes no longer reveal the name or existence of an entity the caller may not see. `GET /v1/actions?entity=` now lists only that entity under `entities`. An action or a field write on a hidden entity is refused as if the entity did not exist. `GET /v1/commands/{id}` shows callers who are not administrators only the status, counts and snapshot.
  
  `examples/backstage-permissions` moves a Backstage permission policy to an authorization model, with tests.
- A portal can show component documentation and API definitions, and search both.
  
  - `kinds[].documents[]` attaches Markdown pages, OpenAPI definitions, text and images to an entity. Readers need the entity's permission and, when set, the rule's facet.
  - The git-files connector's `documents: true` reads an existing Backstage TechDocs folder and API `spec.definition` files. MkDocs does not run.
  - The portal has a Documentation page, API reference pages, and pages and operations in search. `GET /v1/docs`, `/v1/entities/{id}/docs` and `/v1/search` serve them.
  - The Backstage package shows each API's definition. Its `techdocs` parameter adds TechDocs from a git-files connector.
- The container image has every connector and surface that a release builds. A portal that names `builtin:backstage`, `builtin:gitlab`, `builtin:kubernetes` or another of the eleven that were missing now runs in a container without a build step of your own. The compressed image is about 34 MB larger. `seikika install` also works in a Dockerfile that builds on the image, for packages and connectors from elsewhere. The image also starts a portal that has no database, which failed with "Permission denied". The image works in `/portal`, so a relative path such as `root: ./catalog` finds the portal's own files, as it does when you run `seikika serve .` there.
- A portal that runs connectors can run on several instances that share one Postgres database.
  
  - One instance runs the connectors. Another takes over about 10 seconds after a crash, or in under a second when the first is stopped. An action that was in progress is not run twice.
  - On SIGTERM an instance refuses new actions with HTTP 503 and finishes those it is running, for up to `SEIKIKA_SHUTDOWN_GRACE_SECONDS` (8 by default).
  - `GET /v1/connectors` shows which instance runs the connectors in `control`.
  - Stop the old instance before the first upgrade to this release. Later upgrades can replace instances one at a time.
  - A connector whose first read fails is read again after 10 seconds, with waits that double up to 10 minutes. `GET /v1/connectors` lists failed reads with their error.
  - A request to preview, run, approve or cancel an action no longer fails with HTTP 503 when the catalog is published while the server prepares it. The server prepares it again on the new catalog.
  - An approval that arrives before a connector registers again, for example after a restart, answers HTTP 503 with `connector-unavailable`. Before, it could fail the run as `preview_stale`.
  - A run that needs no approval answers the same while its connector is not registered. Before, it was recorded and failed at once. Preview it again when the connector is back: the first preview could not list its effects.
  - A run in a child portal's clone no longer fails when the parent portal reads the same clone at that moment.
- The GitHub connector can create a repository from a versioned template as a previewed and approved action. Set `templates` in its configuration. The catalog records the template version each repository came from. Start from `examples/create-service`.
  
  The action run page links to its target in the catalog and to the result in the source system.
- Check expected subjects for imported scorecards and surface execution gaps in the repository onboarding checklist.
- People can sign in to a shared portal with their GitHub.com accounts. Set `SEIKIKA_AUTH_MODE=github` with `SEIKIKA_GITHUB_CLIENT_ID`, `SEIKIKA_GITHUB_CLIENT_SECRET` and `SEIKIKA_PUBLIC_URL`. A person is the catalog `User` whose `externalIds` contain `github-id:` and their numeric account ID, or `github-node-id:` and their GraphQL node ID.
  
  The Backstage package's `githubIds` parameter reads those IDs from the `github.com/user-id` annotations of the connector entry you name. A map rule can now read `connector`, the name of the entry that delivered the record.
- One downloaded program is enough to serve a portal.
  
  - `seikika install` also fetches the `builtin:` connectors and surfaces this machine lacks, from the release of the CLI, and pins them in `seikika.lock`. For a portal with permissions it fetches the OpenFGA server and checks it against a digest in the CLI. It uses programs that are already beside the CLI or on `PATH`. A program it cannot fetch is a warning, and a download that does not match its digest is an error.
  - `openfga` is found beside the CLI and in the install cache, so `SEIKIKA_OPENFGA_BIN` is needed only for another copy.
  - `--admin` is optional for `seikika init --from-catalog`. Without it the portal has no administrator. `--org-from` is still required.
  - The printed steps create a token for a program, which needs no person in the catalog.
  - The server's log holds colour codes only when it goes to a terminal, so the file that `serve --detach` writes is plain text.
  - `seikika init` writes files that only the operator and their group can change, also under a umask that lets everyone. With `--from-catalog` it says so when no named repository defines the portal's owner.
- A portal keeps serving through stops, outages, load and upgrades.
  
  - An upgrade with unchanged files becomes ready without `SEIKIKA_REPLACES_POLICY`, from 0.17 and 0.19 too. If the database serves another policy, `/readyz` answers with the code `policy-not-approved` and says what to do.
  - On SIGTERM the server answers every request that has arrived before it exits.
  - When the database cannot answer or accepts no writes, requests get HTTP 503 with `Retry-After` in at most a few seconds. Permission checks without an answer are a 503 too; they were a 502.
  - OpenFGA is started again when it ends.
  - A connection whose request stops arriving is closed after 30 seconds.
  - With several instances, a read waits for a change that another instance has published. It used to get a 503.
  - A read that reaches an instance before its first catalog is loaded waits up to 5 seconds for it.
  - When the database host is lost, work that waits for an answer from it ends within seconds, so the portal goes on as soon as another host takes over. A database that only stalls for a few seconds interrupts nothing. Reads and catalog changes need fewer round trips to the database, also when two instances publish at the same time.
  - When Postgres does not confirm changes because its synchronous standby is away, reads go on and a change, an action or an approval gets HTTP 503 within about 30 seconds. A batch from a connector also gets an answer in that time on a portal with one instance. Changes that waited could take all database connections of an instance, and its reads failed with them. Each instance keeps 2 more connections for reads.
  - When the portal cannot confirm that an action was stored, the error names its run, so you can look before you try again. So does the error for a confirm token that was already used.
  - With several instances, all of them start on a change at the same time. Reads that arrive during a change wait about half as long. Each instance asks the database for changes ten times a second instead of once.
  - `/metrics` has `seikika_connector_failed_reads` and `seikika_connector_freshness_seconds` for each source. `ops/alerts` has rules for failing and slow requests, failed publications, sources that fail or are read too seldom, a full connection pool and missing metrics. Requests whose sender gave up are counted with status 499.
  - When a built-in connector's process ends, its successor reads the kinds without a `freshness` policy again. A full read that fails is tried again until one succeeds.
  - A record that is too large for a connector's frame is left out with a warning, and the other records arrive. NUL characters in a connector's message are replaced, and a record whose id is longer than 2,000 bytes is quarantined.
  - Blocks in documentation pages take memory in proportion to the page.
  - A panel or workload rule that reads a field of a `kindExtensions` namespace is withheld from callers who may not read every field of that namespace.
  - `/v1/views/home` counts only the entities that the caller may see.
  - A search that races a catalog change starts again at once. It could take over 10 seconds.
  - An instance stays ready while the catalog keeps changing, as long as it keeps publishing.
  - A text search in `/v1/entities` compares a title only for callers who may read it.
  - A filter on `/v1/entities` and in the MCP tool `query` can no longer hold up other requests. One that does too much work for one entity gets HTTP 422 with the code `filter-too-expensive`. Patterns of `matches` must be literal strings, and lists written inside `all`, `exists`, `map` and `filter` hold only literals. A slow filter's page may end early with a `next_cursor`.
  - Filters nest brackets at most 9 deep.
  - A caller who sends many costly filters at once waits for their own, and gets HTTP 429 with the code `too-many-filters` and `Retry-After` when too many wait. The same holds for `/v1/search`, `/v1/docs`, tool panels, graphs, scorecards, campaigns, collections and the reads under `/v1/views/`.
  - One person uses at most 4 of the 8 live reads that an instance runs at once. That it was busy is no longer repeated to later readers of a panel.
  - A stored panel reads at most 5,000 records and says when there are more.
  - A team's panels and `/v1/views/home` leave out entities whose owner the caller may not see.
  - The Rust SDK sends a remote connector's large result in several requests, and `/v1/ingest` accepts a batch of up to 8 MiB instead of 2 MiB.
  - With the `backstage` setting, what one repository's `Location` names on GitHub can no longer fail the read of the other repositories. The connector keeps at most 64 MiB of descriptor files for each repository, and a repository without commits counts as empty.
  - Each instance's OpenFGA opens at most 10 database connections instead of 30. `OPENFGA_DATASTORE_MAX_OPEN_CONNS` changes that. The server warns at start when the database accepts too few.
  - The database keeps the newest 500 input versions and snapshot summaries. Migration 0011 runs at the first start.
  - `/metrics` reports HTTP requests, database connections, failed publications, permission decisions, action runs and connector lag. `seikika_snapshot_lag_seconds` is now 0 while nothing waits to be published, so an alert on it no longer fires on a quiet portal.
- The kubernetes connector can sign in to Amazon EKS, Google GKE and Azure AKS with the identity the portal runs as. Set `signIn` in its config. It gets a short-lived token for each read, so there is no key to store. In the Backstage package, set `workloadsNamespaces` to fix the one namespace each component may show workloads from.
- A component's page shows the events and the current CPU and memory use of its Kubernetes workloads, read from the cluster when someone opens them. It can also show pod logs. Logs are off until you set `logs` in the kind's `workloads` rule, or `workloadsLogs` in the Backstage package, and let the connector read `pods/log`. The portal stores none of these. Apply `read-only.yaml` again to let the connector read events and metrics. Connectors can answer questions of their own with the new `read` command.
- A component's page shows what it runs in Kubernetes: each workload's state, pods and problems. Add the new kubernetes connector for each cluster. It needs list access only and reads no Secrets or logs. Catalogs that carry Backstage's Kubernetes annotations work unchanged through the Backstage package. Start from `examples/kubernetes`.
- `seikika token list` prints the access tokens in a portal's database, and `seikika token revoke` ends some of them by ID or all of one user's. The next request with a revoked token gets HTTP 401. `seikika token create` prints the ID to revoke.
- The portal can send notifications by email, to a Slack incoming webhook and to any receiver of signed webhooks. Configure them under `notifications` in the manifest; they need Postgres. A message holds the title and a link, and access is checked again before it is sent. Webhooks reach public addresses only, unless `SEIKIKA_NOTIFY_INTERNAL` allows a host and port. People can mute a connector and turn email off in their notification settings.
- Operations, search, Home and Documentation answer what reviewers of Seikika's own portal could not find out.
  
  - Operations says each problem in a sentence with its next step, and keeps codes and places in a detail. It waits until every source was read before it reports what the catalog lacks, and it names connectors that delivered nothing.
  - Items that a source reports and another source leaves out are listed under "Left out of the catalog", with the connectors on both sides. They are no longer counted as problems. `GET /v1/views/ops` has them by kind as `unlisted`.
  - Search finds a thing by part of its name before the files below its folder. It says how many matches there are when it shows fifty, names assessments and findings after what they judged, shows the owner that the item's own page shows, and asks for a word when it has none.
  - Home says how many more things a team answers for because they name no owner. Going back finds the table scrolled to the row that was opened. `DataGrid` does this for a grid with a `place`.
  - Notifications lists the requests that wait for the reader's approval first, read or not, until they are given. It names actions and items as Home does. Older messages stay open on the way back, and an error is said where the reader is.
  - Links under "On this page" lead to their section again, and the list stays open on the way back. Documentation says how many items of a kind have pages. An address that nothing has is explained.
  - The connections page uses names and words where it showed ids and field names.
  - Catalog cards say how many entities at a level are not confirmed yet. A campaign without any result waits for scorecards instead of showing 0%.
- Pages of a large catalog open faster. An entity page that uses expressions converted the whole entity again for each one; it now does so once. Record kinds that one connector job prints are read together instead of one run for each.
  
  - The workspace connector's files jobs accept `documents: true` and send the text of Markdown files, so a portal over one repository can show its handbook.
  - While sources are still being read, every page says how many and fills in by itself. "Nothing right now", "Not found" and "No entities match" no longer stand for "not read yet". `GET /v1/snapshot` has the count as `reading`, and `unreadable` for administrators.
  - Operations opens with its problems, groups ids of one kind that no source lists, and names each source that could not be read with its error. `GET /v1/views/ops` has them as `failed_reads`, and what a connector warned about as `warnings`. Home tells administrators how many there are.
  - Going back returns to the same place and link, with the search or filter as it was. Focus stays in the page after an update, a refresh or taking an announcement back.
  - An announcement that was not sent keeps its draft, and Notifications says when the list could not be updated.
  - Search finds the best match in the whole catalog first, not among the first fifty ids, and shows who answers for each result.
  - Taking an announcement back asks once more, since it removes it for everyone.
  - An entity's checks no longer count a rule that waits for its first review as failed.
  - Documentation is listed by kind.
  - A team's page lists everything the team owns, including standards, and matches the count on the home page.
  - Long names no longer push search, Operations and entity pages past the edge of a phone, and search shows readable names for entities without a title.
- The home page says when what your teams own was last read from its sources (`read_at` in `GET /v1/views/home`). The table of a catalog kind starts higher in the hosted portal, a finished request opens what it made, and `DataGrid` has a `compact` prop. The Backstage package labels direct dependents "Used directly by".
- API pages show an example of each JSON body with a copy button, made from the schema where the author gave none. A `Group` has a `description`, an `email` and `links`, which the Backstage package fills. After you send a request, the page follows it from approval to the checked result. While the portal loads, it shows its name and the page you are opening. Operations lists every entity that names something the catalog lacks, including its owner.
- Setting up a portal over existing Backstage catalog files takes one command, and edits arrive in seconds.
  
  - `seikika init --from-catalog DIR --org-from REPO --admin EMAIL` writes the connector, the permission policy and the administrator. It lists the choices when you leave out who may define groups or who administers, and never picks for you.
  - The git-files connector notices when a file it read from a local checkout changes, or a repository is added or removed. Local checkouts no longer need `freshness`.
  - Connectors written with the Rust SDK can implement `Source::changed` to ask for a full read when their source changes.
- The hosted portal opens on what your teams own. Search suggests entities, documentation and API operations while you type, and an account menu holds your name, the theme and sign-out. An `owner` field that holds a group or user id names the entity's owner. A page lists the names it uses that are not in the catalog.
- The home page of a portal starts with what needs the reader: approvals, requests that failed, urgent messages, failing rules, and entities of their teams that refer to something missing or deprecated. It also says what was checked and found in good order, and which requests still wait for somebody else. Lifecycles such as `experimental` and `deprecated` stand out in lists and on entity pages. `@seikika/ui/entity` exports `lifecycleTone` for the same purpose.
- The portal has an inbox. It shows approvals that wait on you, how your action runs ended, and messages from connectors, with read and unread state. People see a notification only while they may view the entity it is about. Set `notify: true` on a connector to let it send. Read the inbox with `seikika notifications`, the `list_notifications` MCP tool or `GET /v1/notifications`.
- The hosted portal works better on a phone: filters open from one button so the list starts on the first screen, and the tables in Operations and Kubernetes become labelled rows. The home page reads up to 1,000 messages and says when older ones were not read. Opening another page loads the newest catalog by itself. When the server is down, the page says when its data was loaded. Documentation pages show their owner and lifecycle, and code blocks have a copy button. A field that lists links shows them as links. The keyboard focus stays in place after a retry, a dismissed announcement and changes in the inbox. Portal setup is listed only for administrators.
- The SCIM connector removes a user whom the identity provider deactivates or deletes from the portal and from every group that lists them. Before, a user sent with `active: false` stayed, and a deleted user stayed on the member list of their groups.
- The SCIM connector follows a rename. When the identity provider changes a group's name or a user's `userName`, the connector removes the record under the old name and updates the groups that list the user. Before, the old group stayed in the portal with its members.
- A component's page shows what the team's other tools know about it: GitHub, GitLab, Azure DevOps, Jenkins, Argo CD, SonarQube, PagerDuty, Sentry, Jira, Grafana, Datadog and GitHub's security alerts. Include the package for each tool from `packages/tools`. Each one but Datadog's reads the annotation of the tool's Backstage plugin, so catalogs work unchanged. A team's page gathers the open pull requests, alerts, incidents, issues and errors of everything the team owns. The new `http` connector reads any other JSON API from settings, and a manifest's `panels` rule shows the result. The portal also draws a tech radar from the file Backstage's plugin reads, shows decision records and READMEs among the documentation, and draws Mermaid diagrams. Start from `examples/tool-panels`.
- The first reads after a catalog change no longer wait for OpenFGA when the snapshot's own relationships settle who may see what. A rule that uses `and` or `but not` still asks OpenFGA when groups below it contain each other. Set `SEIKIKA_AUTHZ_CHECKS=verify` to compare the two, or `openfga` to ask OpenFGA every time. Reads also share their Postgres publication checks, and a read of one entity no longer walks the whole catalog to find its relations.
  
  `seikika run --approve` in a checkout now ignores a group relationship the authorization model does not admit, as the server does. It also decides groups defined with `and` or `but not`, which it used to refuse.

### Patch Changes

- In the Backstage package, only an administrator reads an API's `providers` and `consumers`. Those fields list every component, also one that a reader may not see. The API's relations still name the components that the reader may see.
- `seikika assess brief` and `seikika assess refresh` no longer run connectors that supply nothing to the entity, such as a runner that tests every crate. `assess brief` takes several entities and briefs them from one run. With `-o json`, several entities print an array. When `--skip` leaves out a connector that supplies the entity's kind, the error names it instead of saying only that there is no such entity.
- `seikika serve --detach` returns once the portal has read its entities, not only once it answers. On a new database a token used right away no longer gets HTTP 403 `identity-unmapped`. It waits at most 15 seconds, and says so if a connector still reads. `/readyz` counts those connectors under `connectors.reading`.
- Clearer answers while you set up a portal over catalog files.
  
  - `seikika init --from-catalog` lists the people it found, not only the groups, when you leave out `--admin`. It also says that a group makes every member an administrator.
  - A portal's owner whose name has special characters no longer gives a manifest that cannot be read.
  - A request such as `/v1/entities/component:default/web` still answers 404, and now says to write the slash as `%2F`.
- Graph reads now report a permission service failure as HTTP 503. Hidden and missing entities still return HTTP 404.
- A filtered catalog link opens on the current catalog. If the catalog changed while the page loaded, it asked the reader to update and showed no list.
- When `seikika install --frozen` finds a package or connector that `seikika.lock` doesn't pin, the error now says how to pin it: run `seikika install` without `--frozen`, then commit the lockfile.
- When GitHub's API refuses a dataset's artifact download, the error now gives the HTTP status it reports and says whether the cause was a rate limit, the token's access, a missing artifact or an expired one. It said only `dataset adapter failed` before.
- `--help` no longer prints the values of `SEIKIKA_TOKEN`, `SEIKIKA_CONNECTOR_TOKEN` and `DATABASE_URL` when they are set in the environment.
- `/metrics` has `seikika_connector_incomplete_read`, which is 1 while the last read of a kind left something out, such as a catalog file with an error. `ops/alerts` has a rule for it, `SeikikaSourceIncomplete`. Such a read does not count as failed, so `SeikikaSourceFails` does not report it.
- The permission model that `seikika init --from-catalog` writes lets an entity's owners and the portal's administrators request actions on it. Before, everyone got HTTP 403 for every action.
- `seikika init --from-catalog` includes the Backstage package of its own release. It named the package of 0.17.0, which has no `techdocs` parameter and no `annotations`, so documentation pages and tool panels could not be added to the new portal.
  
  The Git files connector now logs why it keeps the groups and users it had, for example when two files declare the same person. Before, only an administrator's `GET /v1/connectors` showed the reason, while someone who had been removed from a team kept their access.
- The `github` and `git-files` connectors fail a read when GitHub answers 404 for a listing, such as after a credential loses access. They reported an empty organization before: the read counted as fresh, and a catalog with a single repository lost it. A service template whose tag is missing on GitHub.com is reported as not found. GKE sign-in asks for the scopes that Google's own plugin asks for. Notification email greets the mail server with the sender's domain. A failed sign-in request is logged with its cause.
- Legacy checkout scans now run Cargo once for crates and dependencies and Expo once for apps and workspace records. Records still arrive in their original order.
- Long documentation pages are read one after another, and the answers that wait for their readers have a limit. A person who opens many long pages at the same moment can get HTTP 429 with `Retry-After`. Short pages open meanwhile.
- A connector's message to the owners of an entity reaches them when the catalog comes from Backstage, where the owner is in the `owner` field. Before, the portal accepted the message and nobody received it.
- Assessment quotes and citations in a portal nested in its repository now resolve from the root of the Git checkout everywhere. Before, a report run from inside the portal looked for them under the portal, so its `quotes-hold` check rejected quotes that `seikika assess check` accepted. Briefs and quote errors now say where the paths start.
  
  Outside Git, the report now resolves them from the portal directory, as `seikika assess check` already did, or from its parent when the portal is `.seikika`. A report from an exported tree without `.git` can therefore stop finding files outside a nested portal.
- `seikika describe portal --results` no longer says that a new waiver covers a passing rule when the committed results were recorded before the waiver. When those results already score another of the portal's waivers, its `outcome` is `unrecorded`, so meta-waiver's `still-needed` passes until the results are updated and then judges the waiver on them.
- A portal starts even when another program takes the port meant for OpenFGA. It used to wait 20 seconds for a server that had already stopped, and then give up. Now it tries other ports, and says so if OpenFGA keeps stopping.
- A shared portal restarts under another spelling of its path, or on another machine, without `SEIKIKA_REPLACES_POLICY`.
  
  - The policy digest leaves out the paths that Seikika adds itself, so the same files always give the same digest. A database that still holds the earlier digest of the same policy continues without a setting.
  - When `seikika serve --detach` times out, it prints the server's warnings in place of its own requests, and `--stop` then finds the server.
- `seikika assess check --queue` no longer runs connectors that no rubric reads, as the plain check already did. With `--with-briefs`, it still runs them, because a brief can include their facts. It first names them and prints the `--skip` option that leaves them out. Campaign queues run every connector as before.
  
  `seikika assess check --rubric` no longer reports valid assessments of other rubrics as invalid because it left out the connector behind their subjects. It can run more connectors than before. A run manifest now records the connectors a check left out as skipped.
- Asking for a refresh while the catalog is being published now waits for the new snapshot. Before, the request was refused with 503 and the entity page showed an error.
- Repeated graph and entity reads reuse relation lookups within a snapshot. The first read builds the lookups it needs, and each read still checks the caller's permissions.
- Actions of federated child portals keep working after an upgrade replaces the `seikika` program at its path while a portal runs. On Linux their previews, runs and checks failed with `cannot start …/seikika (deleted)` until the portal was restarted. Restart the portal after an upgrade all the same, because it serves the old version until then.
- Sign-in by email no longer refuses a person whose identity provider returns their email in another case than the catalog. Uppercase and lowercase ASCII letters now count as the same, and `/v1/me` and decision records use the catalog's spelling. If two catalog users have emails that differ only in case, each still needs the exact spelling.
- Scorecard lists now count visible levels directly. Scorecard detail, view and eligibility requests prepare only the requested scorecard, reducing work when several cards score the same entity.
- In the report, the page of a standard's track, campaign or rubric links back to the list that holds it, from its breadcrumb, its kind and the list beside it, and the menu highlights that list. They used to point at the meta-standard side, which leaves the item out.
- When `seikika serve` cannot use its state directory, the error names the directory and `SEIKIKA_STATE_DIR`.
- Entity views in the REST API and MCP now apply the same relationship visibility rules as catalog and graph reads.

## 0.19.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Allow portal owners to require file-size scores for an independent inventory of tracked paths.

### Patch Changes

- Graph queries now expand all neighbors at each depth together, reducing the time to explore highly connected entities.
- Action, refresh, command and native-field routes apply the same visibility check as entity reads.

## 0.18.0

**No portable release.** Only the Node connector shipped. The CLI and
matching connectors stayed at [0.17.0](https://github.com/seikika/seikika/releases/tag/v0.17.0).
See the [release review](.seikika/release-retrospectives/reviews/815.json).

### Minor Changes

- The task-runner package adds an optional inventory for named checks and scorecards for gradual TypeScript, ESLint and Clippy adoption.
  
  The Node connector now references its published retry options type in JavaScript.

### Patch Changes

- Starting several OpenFGA instances in one process no longer fails when two of them pick the same temporary configuration directory.

## 0.17.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Breaking change for checkout packages in 0.17. Packages now select their own measurements. Install the matching seikika-facts utility and runner.
  The new Expo, Storybook and GitHub Actions packages use Node.js 22 or later.
  Move Expo, Storybook and workflow globs into the package parameters. The new
  sources are pnpm-expo, storybook and workflow-inventory. Keep older package pins
  to retain existing source provenance. The workspace executable has retired.

## 0.16.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Package reviews now track configured guide changes. Reassess adapter portability
  and upgrade guidance against the revised criteria. Maintainers can check each
  package guide for a parameter reference and a fixture walkthrough.
- Computed fields can now follow up to six named relations in either direction.
  Backstage operators can see which components provide the APIs a component consumes.
  Upgrade the engine before adopting this Backstage package.
- The operator plugin now offers one optional `seikika` skill. Replace named command
  skills in installer selections and refresh the lockfile. CLI commands and the MCP
  bridge remain available. See the [migration guide](https://seikika.com/agents/operator-plugin/).

## 0.15.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Retrieve pinned datasets from operator-selected directories, HTTP, S3, GitHub Actions or a local adapter. Share verified bytes across reports and assessment reads.
- Require independent publisher signatures and local per-component grants with --dataset-grants. Readers recheck grants on cached and remote dataset reads.
- Opt into incremental evaluation on server refreshes. Use SEIKIKA_DERIVATION=verify to compare results and serve the full recomputation, then choose incremental to reuse unchanged work.
- Preview report inputs and opt into per-connector collection, comparison and coordinated reuse across local reports.
- Route planned input tasks through operator-selected workers with bounded replies, exact inventories, attempt checks and offline replay.

## 0.14.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Export a portal tree once and read its pinned records, native values, assessments and public child reports offline. Use the version 1 dataset format to exchange connector data with Python and SQL or carry original observation packets under an existing plan.
- Capture a private set of portal inputs once and reuse it across offline reports, assessment reviews and local component trees. Read existing store snapshots through a trusted adapter. Keep the same CLI build for capture and replay. Public v1 observation files and ordinary live reports keep their existing behavior.

### Patch Changes

- Compare published checks across federated reports, filter by source fields and trace a result
  back to its publication. Read-only federations with repeated checks open in a searchable
  directory with group comparisons, shareable filters and a link to the operator layout.
- Choose two publications in a federated report to compare matching checks, inspect one-sided coverage and follow each result to its evidence. Save or share the comparison using its URL.
- Keep shared findings from silently opening on a different edition after a reader downgrade. Limit comparison processing to the selected publications and separate report queries from presentation.
- Explore software from its inventory, follow a record to its checks and available actions,
  and review the standards themselves. Shared findings can verify a static report’s data ID.
  
  Correct the explanation of why a rule needs explicit tests for passing and failing examples.
- Read a scorecard or rule, explore its results and inspect the quality of the definition in three linked views. Keep filters when switching views and trace each failed quality check to its evidence.

## 0.13.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Reuse verified measurements across local and CI reports with `seikika report --observations`. Capture once or import existing results with a trusted plan, compare them with live measurements and re-evaluate current rules without rerunning tools. Existing reports keep their collection behavior.

## 0.12.2

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Patch Changes

- Check a staged portal's effective policy against the serving deployment before a rollout.
  The Cloudflare example also waits briefly for a cold snapshot before retrying an initial catalog read.
- Language classification now uses `seikika-linguist` 0.2.0. `seikika-cli` and `seikika-languages` 0.10.0 to 0.12.1 are being yanked: they bundled `seikika-linguist` 0.1.1, whose `.gitattributes` matcher was translated from git's GPLv2 `wildmatch.c`. Upgrade to this release. `.gitattributes` is now matched by `gix-attributes`, so macros defined in the root `.gitattributes` (`[attr]vendor linguist-vendored`) now apply to linguist attributes, as they do in git.
  
  Linguist's newer definitions add 20 language names, among them ARM Assembly, DAX, HLASM, Maple, PL/I and Vim9 Script. A `languages.registry` entry with one of these names no longer needs a `type`. An entry whose id matches one of them under another spelling now fails `seikika validate` with "would take Linguist's id": rename it to Linguist's name.
- PostgreSQL store startup now limits each migration lock wait to one second and each migration statement to 30 seconds. Shorter database timeouts still apply. If a lock blocks startup, retry after the competing transaction finishes.

## 0.12.1

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Patch Changes

- Follow the guide links from package listings, actions, plugins and the server image to find setup instructions. Each guide links back to the corresponding distribution or source.
- Show the Seikika repository and its component scores in the organization report. Federated reports can share repeated field origins within a child publication.
- On phones, open All sections to switch report views. The overview brings check
  outcomes higher on the page and distinguishes unassessed items from failures.

## 0.12.0

### Minor Changes

- Add a standalone evidence verifier, an OpenClauseSpec draft and a portal
  runner example. Use `seikika tools overview` for checkout inventory.
  Remove `tools find`, ecosystem suggestions and workflow previews.
  Supply normalized per-file outcomes to coverage in place of native tool reports.

### Patch Changes

- Explore relationships and campaign gaps, save report views locally, compare
  snapshots and print a brief. Keep work checks separate from meta-standards.
  
  Try the public OpenClauseSpec 0.3.0-draft.1 with the independently versioned
  seikika-core library and seikika-verify CLI. See https://seikika.com/start/openclausespec/.
  
  Pass an explicit installer to tools config with --for. In seikika-exec,
  held_before and the first argument of observation now use Option<bool>.
  A historical run with no baseline cannot establish that the action caused
  an observed effect.

## 0.11.0

### Minor Changes

- The languages and open-code-review packages add their facts to the core's `Unit` and `Language` instead of declaring kinds of their own, so a portal shows each project and each language once (D01M9G7X9HH856F7EC2M41ZZ1SE).
  
  - **languages.** `CodeUnit` is gone. Each `units` group names the ecosystem of the core's units it counts (`cargo`, `npm`, `python`, `go`, `standard-package`, `agent-plugin`, or `repository` for `.`), and tokei's `code`, `comments`, `blanks` and `lines` land on `unit:<group>/<path>` under `tokei`. A unit's file count and primary language are the core's, from Linguist. Rename your groups and read `entity.tokei.code` on the Unit. The tokei connector still emits `code-unit` records, so a portal can declare the old kind over them.
  - **open-code-review.** `ReviewLanguage` ("Reviewed language") is gone. `<name>-languages` rates the core's `Language`, with OCR's coverage under `ocr` (`entity.ocr.reviewedFiles` and the rest). The portal needs a `languages` section, even `languages: {}`, and `skipLanguages` takes Linguist slugs, such as `shell` where it took tokei's `sh`. A language tokei counts that Linguist finds in no file is no longer rated.
  - **tokei connector.** `source-file` records carry the `slug` of the Linguist language their counts belong to.
- Reports carry each kind extension's `display` under the kind's `namespaces`, so an extension's fields read in its owner's words: `ocr.reviewedFiles` is "Reviewed by Open Code Review: Reviewed files", not "Ocr reviewed files". On an entity's page, an inbound relation the page does not name reads as the other kind words it and names that kind ("Language · Reviewed file"), after the relations the page names. With both standards and meta-standards in a report, an entity's level counts only the scorecards on its own side, everywhere it is shown: the Overview, its kind's list and roster, and its page's header. A meta-standard that rates a work entity, such as a language profile's own card on Rust, no longer sets its level; the list says which scorecards it sets aside, and the entity's page marks that scorecard's chip "Meta-standard" and lists it last. A scorecard's own level names rank by their height, as their colours do, so Open Code Review's "checklisted" counts as silver rather than gold. The open-code-review package labels a reviewed file's `ocrLanguage` "Language".
- Publish named software inventory collections with shared grid columns and kind-specific cards. Use typed traits to evaluate a shared standard across concrete asset kinds. Declare bounded relationship targets and optional endpoint cardinalities, and navigate imported Backstage dependencies in either direction.
- Reports show what the code is written in. `Language` and `Unit` are listed with the work's kinds rather than in the meta-catalog, because the core now declares them `role: standard` (D01M9EKW8TNHM234TH7H35BRR3J); a scorecard on either is a standard. The overview opens with the share of each language, in Linguist's colours, and names the languages whose files no profile covers. A crate's or package's page says which languages its unit is written in, a language's page shows its place in the whole and links its standards, and the Language list sorts by share.
  
  A kind's `display` takes `sortBy`, the field cards and the grid first sort by (`-share` puts the largest first), and cards now follow the grid's sort. `@seikika/ui` adds `ShareBar` for parts of a whole, a `swatch` on `Badge`, and `sortRows`. Pages of a kind no scorecard rates leave out the scorecard count and level rings.
  
  A field that refers to an entity, such as a unit's primary language, shows the entity's name on cards, in the grid and on its page; `DataValue` takes `entityName` for this. When two kinds link an entity through relations of the same name, its page lists each kind's links separately, titled with the kind. A display label for the inbound side (`^name`) may name a `ref` field as well as a relation.
  
  The `seikika-languages` connector adds `coverage` to each language (`yes`, `missing`, or `not needed` when every file is left out) and `leftOutFiles`, the count of files left out: those an `exclude` entry matches, and generated or `.gitattributes`-vendored files that no dialect names, writes `share` as null for a language none of whose bytes count, such as data and prose, and gives a share below 0.1% to a hundredth instead of rounding it to 0. A language's page names Linguist's generated and vendored counts on their own line, apart from the files left out. Under the language card, the overview says the status and the repository level in one line and links the status card below the inventory.
- A scorecard can declare `role: meta` or `role: standard` when it rates the other side of its kind; without one it takes its kind's role, as before (D01M9G81BV4VF2JAF993WB1PPG1). `meta-language` declares `role: meta`: it rates whether the portal's profiles give each language standards, so it stays with the meta-standards now that Language is a kind of the work.

### Patch Changes

- Make portal and report headers more compact on phones and wrap the main navigation. Group the meta-standard views under a disclosure. Keep the report identity and score distributions readable in print while removing screen controls.

## 0.10.0

### Minor Changes

- Add an optional logo and brand color to portals and generated reports. The logo travels with the report for offline use, and Seikika adapts the navigation marker and header rule for contrast.
- Report which detected programming languages lack explicit standards. The language resolver
  publishes gap counts and example paths, and the meta-scoring package offers an advisory
  scorecard with opt-in ratchet enforcement.
  
  Component portals inherit Git attributes above their language root and honor empty Git
  inventories when their source directories contain only ignored files.
  
  Language ratchets require a completed scan and collect language records fresh even when
  the local report cache is enabled. External language roots work with saved baselines.
- The core resolves every file to a Language and the Units that own it (D01M9CRSW2S96VQCG91H9CDSGZN). Two reserved kinds, `Language` and `Unit`, are fed by the new `seikika-languages` core connector when the manifest has a `languages:` section, which also holds per-language profiles: tools by role and run mode, standards, review checklists, skills and dialects. `seikika resolve PATH` answers for one file, even one that doesn't exist yet, and `seikika skills preflight` starts with that answer. Classification follows GitHub Linguist through the `seikika-linguist` crate.
  
  The `languages` package now adds tokei's counts to the reserved `Language` as `tokei.*` fields instead of declaring its own `Language` kind: read `entity.tokei.code` where you read `entity.code`, and add `languages: {}` to a portal that includes the package. Entity pages show a Language's share, profile and checks, and a Unit's subject and languages.

### Patch Changes

- Select the pinned `meta-scoring` package by default in `seikika init` and `seikika init --yes`. Type `none` at the wizard’s package prompt to skip it.
- Add `service-inventory` for checked-in service declarations and `repository-catalog` for GitLab and GitHub inventory. GitHub's opt-in `repository-inventory` record uses the organization repository list.
- Limit served run details and snapshot diagnostics by role. Bound action command execution and OCI layer downloads, and protect file-backed run state.
- Update the JSON parser used by the portal and CLI to resolve the December RustSec advisories.
- Verify remote database certificates by default. Require HTTPS for remote signing keys, Vault and credentialed webhooks. The secrets client refuses redirects. Shared SCIM deployments require a provisioning token, and the Acme Helm and Score workloads use deployment-provided credentials.

## 0.9.0

### Minor Changes

- Federated reports can recognise explicitly shared federal standards, show team publications
  alongside the authoritative score, and compare like-for-like scores against a federal fleet.
  The report identifies version or definition drift before showing a comparison.
- Federate Port catalogs, delegate actions and workflows to their original installations, and serve a Port-compatible catalog. Evaluate Port’s catalog and scorecard definitions in Seikika and publish the results as Port entities.

## 0.8.0

### Minor Changes

- A kind can declare `role: meta` when it holds records about the standards, so its scorecards count as meta-standards (D01M99MSSYG6AVHB0KMES4WRTK9). The meta-scoring package marks `Finding` and `Waiver` that way, and reports mark reserved kinds. The report keeps the two sides apart: a scorecard or rule page lists only cards of its own role and links to the other side, and the overview counts rated entities for the work alone, with a separate progress line under the meta-standards. Entity pages show one small chip per scorecard instead of a single lowest-level badge, and scorecard and rule pages describe themselves with their description, rationale and rules. In the rail, Meta-standards folds and starts closed, the Catalog item opens and closes its kinds, which start open, and a kind filter appears only for long lists. The meta-catalog lists unused reserved kinds at zero. Level bars and counts on the overview and catalog pages link to the list filtered to that level (`?level=`), the filter can be edited from the cards view, and its inputs sit in one row on wide screens.

## 0.7.0

### Minor Changes

- **Breaking:** actions are now commands on the connector protocol, and executor protocol v1 is removed. A connector lists the actions it carries out in `register.capabilities.actions` and gets `preview` and `run` on its existing session, so one tool both reads a system and changes it with one set of credentials. Name it with `executor: {type: connector, connector: <name>}`; the `in-image` and `http` executor types, `executor-messages.schema.json`, `verify: true` and `seikika install`'s executor packages are gone, and `seikika validate` names the replacement. A preview may return a `plan` that the confirm token covers and the run carries back; a run is delivered once unless its action is annotated `idempotent`; a run that reports effects nobody confirmed fails; a run that carries on names a record it can refresh (`tracks`) instead of answering `status`. Verification now honours `expect.refresh` (`ids` and `selector`) at verification priority, which it previously ignored. `identity` carries only `{mode, principal}`. A `ci:` host of `type: http` speaks the same protocol over HTTP. `seikika connector test` previews each listed action and checks that a run of an unlisted action fails without acting.
- `seikika assess check` runs only the connectors its listing reads: those that create each in-scope rubric's entities and supply the fields its freshness depends on (the subject, the scope field and each criterion's evidence fields), as each kind's `identityFrom` and `sources` declare them, following computed fields through what they read. It names the connectors it leaves out on stderr. On this repository's portal the listing is byte-identical and takes 19 s instead of 148 s with warm builds; a cold run that also tested every crate took 13.5 minutes. A `--queue` or `--campaign` run, a field the manifest doesn't declare, or a computed field that reads related entities still runs every connector.
- The ratchet baseline no longer stores entities a scorecard skips and says nothing else about (`{"level": "skipped"}`), so two branches that each add an exempt or out-of-scope file no longer conflict in it. A baseline that still holds such rows is not stale, and `seikika report --update` drops them. An entity that stops being skipped is now new to the baseline, so the scorecard's `newEntitiesAtLeast` floor applies to it.
- Add the `open-code-review` standards package. It asks Open Code Review how it would review
  each language tokei counts, and whether each rule in `.opencodereview/rule.json` takes effect,
  keeps OCR's built-in checklist, says what tools enforce, has an owner and is compiled from the
  standards. The tokei connector gains a `source-file` record kind, one per counted file. A
  checklist from `seikika skills compile --format review-rule` now says that a failed criterion
  blocks the change and any other comment is a suggestion.
- Package fragments can name their own files as `${seikika:package}/…`: Seikika substitutes the package's directory, so a job runs the code the lock pins and a consumer never copies or names a script.
- The `shell`, `local-code-review` and `infrastructure` packages run their own adapters, so nothing is copied into your checkout. Set `files` for shell, `revision` for local-code-review, and `inventory`, `receipts` and `maxAge` for infrastructure. Shell's `command` and local-code-review's `evidenceCommand` are deprecated and keep working until the next major version; infrastructure's `command` is for a producer you own, and one that names `collect.py` runs the pinned adapter with its arguments.
- `seikika report --baseline` names each connector `--skip` left out that scorecard rules read, with how many rule outcomes that leaves unknown and in which scorecards (`not checked: --skip github-actions leaves 108 rule outcome(s) unknown in maintainer-ci-reliability, maintainer-ci-speed`). A gate skips them on purpose; a health review that copies the gate's flags now sees what it did not check.
- `seikika report --timings` prints how long each connector and the scoring took. `seikika report --cache` reuses a connector's last result when nothing Git can see in the checkout has changed, along with the connector, its config and `PATH`. Results are stored in `SEIKIKA_REPORT_CACHE_DIR`, else `$XDG_CACHE_HOME/seikika/report`. The cache is for local loops: on this repository a repeat report drops from 24 s to 1.9 s with the same verdict. CI should not pass `--cache`.
- `seikika skills compile RECIPE --format review-rule` renders a recipe as a code reviewer's checklist, installed as `NAME.md`. The checklist first lists the rules tools enforce, so the reviewer leaves those alone, then each rubric criterion with its passing and failing examples, then the guide sections. `--check` detects drift as it does for a skill. Point Open Code Review's `.opencodereview/rule.json` at the file to review against the same standard CI and agents use.
  
  The shell package adds a review rubric, `<name>-review`, with five criteria: failure-handling, guarded-side-effects, documented-contract, behaviour-tested and justified-suppressions. `ShellScript` records gain a `hash` of the file's contents, so an assessment under the rubric goes stale when the script changes.
- `ci-calls-tasks` counts only the commands a pull request runs in this checkout: it leaves out post-merge workflows (`pull_request: {types: [closed]}`), jobs and steps whose `if:` requires another event, steps in a working directory outside the checkout, scripts run from a second checkout, lines inside a quoted argument, and composite actions no pull-request workflow uses.
- **Breaking:** the workspace connector is split by audience (docs/design/workspace-debundling.md). Child portals and GitHub organization inventory (`portals`, `git`, `githubOrg`) move to the new `builtin:federation` connector, and assessment files (`assessments`, `assessmentManifest`) to `builtin:assessments`, which the core now declares for every portal's reserved `seikika-assessments` connector, so install `seikika-connector-assessments` beside `seikika` (the release installers, the report Action and the image do). `federation.children` declares `builtin:federation` for you, and the server forwards a GitHub token only to that package. `builtin:workspace` keeps the checkout facts and stops at start, naming the replacement, when a moved key is set. Facts only Seikika's own repository reads move to an unreleased connector, and the generic `doc` record no longer carries `hasStatus`, `hasSources` or `missingDecisions`.

### Patch Changes

- The maintainer connector's `exercised-in-ci` facts and the workspace connector's `notInCi` facts now see through `mise run TASK` in a workflow to the task's `run` body in `mise.toml`, so a check moved behind a task still counts as run by CI. `seikika_connect::facts::tasks` reads those bodies without mise installed.
- `seikika_connect_core::check::parse_batch` parses an ingest body (a JSON array, or one JSON object per line) as `POST /v1/ingest` does; the route now calls it. Cargo-fuzz targets in `fuzz/` run it, manifest validation and CEL, and ClusterFuzzLite fuzzes them on pull requests that reach them.
- The server checks a connector's bearer token in constant time. It compares SHA-256 digests of the presented token and of every token in `SEIKIKA_CONNECTOR_TOKENS`, with no early return, so the response time no longer says how much of a token matched, how long the configured token is, or which entry matched. `SEIKIKA_CONNECTOR_TOKENS` keeps its `name=token` format.
- The workspace connector's `crate` records now list `#[ignore]`d tests: `explainedIgnores` for those whose `#[ignore = "…"]` reason names a repository file that names the crate and runs its ignored tests with `--ignored` or `--include-ignored` (such as an acceptance script), and `unexplainedIgnores`, with their reason, for the rest.
- A scoped refresh of the `git-files` connector emits only the external ids it was asked for. Before, with `splitKinds: true`, refreshing one document such as `#component:alpha` also emitted every other document of that kind in the same file, and a refresh of an id with an unexpected `#` fragment emitted the file's own record instead of reporting the id not found.
- `seikika report -o standard` writes STANDARD.md from the manifest alone, without running the portal's connectors or its gate, so it takes under a second instead of a full report run. Its output is unchanged. It now refuses the gate and page flags (`--against`, `--update`, `--ci`, `--fail-on-unknown`, `--accept`, `--verdict`, `--html`) instead of acting on them.
- `review.py candidate` prints the same commit for the same staged index and parent, whoever runs it and whenever. The candidate now has a fixed identity and dates and is never signed, so rerunning it checks that the staged change is still the one reviewed.
- The `runner` connector's `ndjson` jobs now fail on a line that cannot be a connector message, a JSON line with no `type` or a `record` without `kind` or `externalId`, and name the first such line. They used to drop it without a word, so a job that printed the wrong shape read as a job with nothing to report and every rule over its records passed.
- The SCIM connector sends a delete to Seikika before forgetting the user or group. Before, it forgot the resource first, so when the push failed the identity provider's retry got 404 and the deprovision never reached the portal. It also answers SCIM PATCH with 501 Not Implemented instead of storing the PatchOp body as the resource, which pushed a group with no name and left a removed member in place. Providers must send full replacements with PUT.
- A stale ratchet baseline now lists what `--update` would change, one line per entity (`+` added, `-` gone, `~` changed, at most 20), so a failing `report --ci` names what to look at without a second run.
- `seikika validate` warns (`cel.null-compare`) when a scorecard rule, `appliesTo` or computed field compares an `entity` field with `null` without testing it with `has()`. Reading an absent field is an error in CEL, so `entity.system != null` on an entity without `system` scores unknown rather than fail, and the rule's level can still be granted. The warning suggests `has(entity.system)` instead; scoring is unchanged.

## 0.6.0

### Minor Changes

- `seikika assess refresh <entity> --by <name>` re-pins an existing assessment to the entity's current version after its verdicts were re-checked, records who checked them, and keeps every verdict as written. A new `assess-refresh` skill explains when to use it instead of editing the verdicts.
- Assessments can be checked and rubrics can change without discarding them.
  
  - **Quotes.** A verdict can quote the text it rests on (`quotes: [{path, line, text}]`), and `seikika assess check` refuses a current assessment whose quoted text isn't in the file it names. `assess refresh` refuses to re-pin one whose quotes are gone. A rubric's `requireQuotes: true` makes a quote mandatory. The reserved Assessment kind gains `unquoted` and `unverifiedQuotes`, and meta-scoring's `meta-assessment` gains `quotes-hold` at bronze.
  - **Criterion revisions.** Give every criterion of a rubric a `revision` and its verdicts record the revision they answered. Rewording keeps them, a higher revision makes only that criterion due, and a renamed criterion lists its old names in `replaces`. Adding `revision: 1` to an existing rubric makes nothing due. The reserved Assessment kind gains `dueCriteria`, and `rubricCurrent` now means no criterion is due. `seikika validate` reports `rubric.revision` for a rubric with revisions on some criteria only, and `rubric.replaces` for an old name that is still a criterion or is claimed twice.
  - **`seikika assess impact`** lists what a rubric edit does to its assessments: each criterion added, removed, renamed, revised or reworded, and how many assessments become due, against `--base <dir>` or the merge base of `--changed-since <ref>`. A new `assess-impact` skill says how to act on rewordings.
  - **Findings.** Each fail or unsure verdict is now a `finding` record of the core's assessments connector, with an id (`finding:<rubric>/<subject>#<criterion>`) that survives rewording, renaming and re-assessing, and meta-scoring catalogs it as `Finding` with a `meta-finding` scorecard (`current-question`, `shows-evidence`) that a waiver with an expiry can waive. A verdict's `since` records when its finding was raised, and `seikika assess brief` carries it into the template. **`seikika assess findings`** lists open findings with their owners and states, and with `--changed-since <ref>` exits 1 when a finding closed because its verdict was flipped in place or its assessment deleted rather than by a fresh pass. A new `assess-findings` skill says how to close one.
  - **Calibration.** An assessment's assessor is identified by `name/model@version#config` (`assessorId` on the reserved Assessment kind). A rubric's `calibration` names a directory of cases with expected verdicts and the bars an assessor must meet. **`seikika assess calibrate`** prints a brief without the expected verdicts (`--brief`), then scores each assessor's committed runs for agreement (Gwet's AC1), fail recall and stability, counting only runs on the current rubric hash. Assessments under a calibrated rubric carry `assessorQualified`, `assess check` names an unqualified assessor, and `meta-assessment` gains `qualified-assessor` at silver. A new `assess-calibrate` skill says how to answer the cases blind.
  - **Skill reviews.** Seikika for Seikika's `skill-quality` rubric asks whether a skill routes precisely, whether its steps reach their outcome, whether it forbids the shortcut its check leaves open, and whether its evals would fail an agent that ignored it. It requires quotes and comes with nine calibration cases. The workspace connector's `skill` record gains `hash`, a digest of every text file in the skill's directory. Rules keep no rubric of their own: `scorecard-quality` judges them as parts. The `assess calibrate` brief now leaves answers blank, so a skipped case is unanswered rather than a pass, and names the portal in its scoring command.
  - **A quoted verdict counts as cited.** An assessment's `uncited` no longer lists a verdict that carries `quotes`, even when its reason names no file; `quotes-hold` checks the quote itself.
  - **Reserved kinds** are held to their decisions by `reserved::contract` and a released shape written at each release, and `seikika validate` warns (`reserved.deprecated`) about reads of a deprecated reserved field.
- Connector protocol v1 gains optional features, negotiated through a `welcome` message the portal sends after `register`. Connectors can open their own commands (`open`), keep a connector-wide cursor (`connector_state`), ask for a retry (`retry`), number HTTP batches with `Seikika-Instance` and `Seikika-Batch` so each applies once and in order (`batch_sequence`), and report `progress`. A connector uses a feature only after `welcome` lists it, so v0.5.0 connectors and portals keep working unchanged. The rules now live in the new I/O-free `seikika-connect-core` crate, which `seikika-connect` depends on and which also powers the browser connector sandbox on the docs site. Credentials stay out of the protocol: a connector that rotates a token stores it itself.
- Kinds can declare a `display` block: the summary field, up to eight featured facts with labels and units, and a default grouping. `seikika validate` checks it (`xref.display`), and reports publish each kind's field types with it. A kind's catalog page has cards and a grid; the grid has a menu on each column (sort, filter, group, move, pin, hide), a filter builder whose conditions fit each column's type, and it keeps its filter and sort per list. Entity pages lead with the featured facts. The rail lists each catalog's kinds. Scorecards group by track or kind, which link to their pages. The assessment page shows what was judged, linked to its catalog page, apart from the rubric and the meta-standards that rate the record.
- Each package's kinds declare a `display` block, so reports show the facts that explain a workflow's, an action's, a scanned file's or an OpenSSF check's levels on its card, as the grid's default columns and at the top of its page. The packages now need a Seikika that reads `display`.
- `seikika describe portal` emits `track` and `campaign` records, and rubric records carry `notOneQuestion` and `refreshVerdicts` (committed assessments × criteria). The meta-scoring package adds `meta-track`, `meta-campaign` and the advisory, date-reading `health-campaign`. It adds budget rules: a scorecard's `in-track`, `concise-title` and `short-levels`; a kind's `fields-within-budget`; and a rubric's `one-question`, `short` and `within-budget`. Every limit is a package parameter.
- Reports say which kinds hold the portal's own model (`kinds[kind].model`) and whether each scorecard is a standard or a meta-standard (`scorecards[name].role`). The core works this out from the records that feed each kind, in the same way as `seikika describe portal`. `@seikika/ui` reads these marks through `modelPart`, `kindRole` and `scorecardRole`, and uses kind names only for older reports. A scorecard on a campaign or a track is now a meta-standard everywhere. The rail names each part of the model once: kinds whose tracks, campaigns, scorecards, rubrics or assessments have their own rail item are no longer listed again under Catalog. A federated report's kind pages use the same cards and grid as any other kind, with a Source column and a source picker.
- Rubric criteria take `examples:`, representative cases with the verdict each should get, and assessment briefs list them under the guidance. `meta-rubric`'s gold `discriminates` rule now asks for a passing and a failing example on every criterion instead of counting real assessments, so fixing the last failing subject no longer lowers a rubric. Examples don't change a rubric's hash, so existing assessments stay current.
- Rubrics are judged once each, and assessments are no longer reviewed. The `rubric-quality` rubric judges every rubric, itself included. It asks whether each criterion needs judgement at all (no rule, scanner or other criterion already settles it), whether two assessors would agree, whether the criteria cover the subject's known risks, whether a criterion that always passes is earned, whether the rubric judges the coarsest useful subject, and whether its assessments go stale exactly when what they read changes. The `review-rubric` scorecard rates each rubric: no open finding is bronze, a current assessment is silver, and a clean, cited one with no doubts is gold. It advises and does not gate. `assessment-quality` and `review-assessment` are removed. `reviewScope` now also selects rubrics, so a scope that reads a field only rules or scorecards have (such as `entity.scorecard`) should guard it with `has()`.
- Standards are scored as a graph: judgement is asked at the root and checks run at the leaves.
  
  - **Rules are judged as parts of their scorecard.** `rule-quality` and `review-rule` are removed. `scorecard-quality` asks the rule questions of each scorecard's rules and names the rule that fails.
  - **Rubric criteria a rule could decide are flagged.** `seikika describe portal` reports them in a rubric's `deterministicCandidates` and `determinismHints`. `meta-rubric/judgement-only` fails a rubric that has any.
  - **The root record.** `seikika describe portal` emits one `portal` record per described portal, rolled up from its children and the committed results. The package maps it to a `Portal` kind, with:
    - the deterministic `meta-portal` card;
    - the root rubric `portal-quality`;
    - the advisory `review-portal` card.
  
    Run `seikika assess brief portal:<name>` to ask whether a portal has good meta-standards.
  - **Rubric edits.** `seikika assess check` reports an assessment pinned to an older rubric as stale instead of invalid. A rubric's `assessments` and `refreshVerdicts` count every valid, unambiguous committed assessment, whichever rubric version it answered.
- A new `seikika-connector-tokei` binary (`builtin:tokei`) counts code, comment and blank lines per language with the tokei library, and the new `languages` package turns its records into `Language` entities with real statistics and optional `CodeUnit` entities that break the counts down by directory for any repository layout.
- Waivers end: `expires:` is required, `until:` pins files by SHA-256, and a lapsed waiver waives nothing, so its rule fails again with a `WARN … no longer applies` line. `describe portal` emits `waiver` records, scored by the new `meta-waiver` card, and voice facts from the rebellion journal, scored by the advisory `meta-voice` card. `assess brief portal:<name>` reports roll-up agreement, owners, gated facts and rationales left to judgement, and `health-campaign/closes-when-met` flags a met campaign left open.

### Patch Changes

- `seikika campaign --portal` names the entities still short of each campaign, with the scorecard levels they miss: the first ten in text, all of them in `-o json`.
- `seikika doctor` says how to get a missing built-in connector (`cargo build -p seikika-connector-<name>` in a Seikika checkout, otherwise a release or `SEIKIKA_CONNECTORS_DIR`) and prints the `--skip` list that lets other commands run without the missing connectors.
- A portal without Postgres no longer reports a released action run as busy, or its confirmation token as used, when it happens to start a connector or executor process at the same moment.
- `seikika run --approve` in a checkout now matches group members' user IDs exactly, as OpenFGA does, so a checkout no longer accepts a group approval that the served portal would refuse.
- The add-permission, add-scorecard, assess-entity, review-plan and seikika-authoring skills include runnable examples against the reference portal and three evaluation cases each; add-scorecard also says not to present a failed check as ready for review.
- Commands that run connectors (`seikika report`, `assess brief`, `assess check`) warn when a declared tool is missing or at another version than its pin, and a ratchet regression line names those tools, so findings from an off-pin tool are not mistaken for regressions.
- `seikika test` names the test file of each failing expectation, says why a `score()` lookup found nothing (no such entity, another kind than the scorecard scores, an unknown scorecard, or out of scope), and names the file that declares a computed field that failed to evaluate.
- `seikika tools config` without `--for` names the installer the repository already uses (from `mise.toml`, `.tool-versions` or `aqua.yaml`) and the command to run, instead of a bare usage error.
- Upgrading from 0.5 requires migrating custom Group and User fields to reserved kind bindings, matching CODEOWNERS teams through group external IDs, and giving continuing waivers an expiry. Follow the [0.6 portal upgrade guide](./docs/RELEASING.md#upgrading-a-portal-from-05-to-06). The release image and portal installers include the tokei language connector.
- A kind from a shared fragment whose connector a portal omits is now reported with the portal manifest that lacks it, and an invalid portal's error names the portal and the `seikika validate` command for it.

## 0.5.0

### Minor Changes

- Discover applicable tools and new file types. Compare a team's required capabilities against current-revision execution evidence from its existing tools. Publish per-team coverage and implementation counts in the portal.
- Expose portal-defined consumer checks for paths in preflight. Verify first-party package fixtures and published guide navigation locally. Collect executable-bit coverage from saved Super-Linter v9.0.0 worker results.
- Track every merged release candidate and assess its release retrospective in the maintainer audit.

## 0.4.0

### Minor Changes

- Plan releases across Cargo, npm, Seikika packages and Actions. Version Packages explains inferred changes, embedded outputs and publication prerequisites.
- Scorecards can require a reviewed inventory of expected subjects. Reports identify missing or skipped subjects, and the gate refuses to record an incomplete baseline.
- Assign scorecards and rubric assessments to lifecycle stages and inspect the results in the CLI or exported portal. Reuse current criterion judgments across stages.
- SARIF consumers can pass a portal-relative expectedInventory roster to check that every enrolled file received a score.

### Patch Changes

- Clarify that skills preflight takes one file or one catalog entity per invocation.
- Attach SARIF findings to the covered file when its artifact URI contains escaped characters such as spaces. Path preflight now shows the scorecards for files already observed by a local runner connector.
- Require explicit shared authentication and authorization settings, coordinate catalog permissions across replicas, and persist action confirmation and recovery before reporting success.

## 0.3.0

### Minor Changes

- Include observed failing-rule evidence in preflight for collected subjects. The benchmark authoring standard uses this field to surface the registered practice command when the current draft needs calibration.
- Allow operators to bundle trusted catalog field renderers and named entity layouts into the live portal, Astro reports and single-file CLI reports. Include a framework-neutral authoring contract and React, Svelte and Vue examples.
- Expose versioned editorial assessments beside structural writing scores, including scoped rubric coverage, stale evidence, and actionable review briefs.
- Compile reviewed scorecards and guide sections into task skills, check installed skills for drift, and inspect a working draft through a focused portal.
- Show the configured scope, owner, rule conditions, rationale and repair in generated skills. Return a structured skipped result when a collected entity is exempt.
- Compose independent GitHub Actions for CLI setup, baseline enforcement, and static repo-portal builds.
- Add `seikika init` to choose first-party connectors and standards packages and write a starter portal manifest. Use `seikika init --yes` to set up the Workspace connector and a Markdown link check in scripts.
- Challenge the governing requirement behind an adoption decision or definition and prepare a hearing draft for its maintainer, operator or package author.
- Declare local component portals in a monorepo, validate their standards tree,
  and compose their independently scored reports. GitLab project records now
  expose the project ID and full owning namespace.
- Discover path and entity obligations before editing with `seikika skills preflight`. Generated skills use the same command and can name a separate CI portal. The lookup also resolves the meta standards for definitions in a portal manifest and its local file includes.
- Explore federation sources, team ownership and catalog relationships with reusable disclosure tables and directed graph neighborhoods. Group visible entities by properties and relationships and retain a reader's view across navigation.
- Show the resolved scorecard description in compiled skills so an operator's configured thresholds appear in the agent's instructions.
  
  The operator plugin includes a procedure for authors and operators to select, author and test a standard-derived skill in a consuming checkout.
- Let portal adopters challenge or reject a versioned standard from any source, review the evidence, and independently govern a scoped local gate. Report deliberate rejection and verified recovery across federated portals.
- Show configured Cloudflare Cron Triggers alongside Worker deployments in a service environment. Operators can enable the new read with `includeSchedules`.

### Patch Changes

- Preserve federation scope and alias observations, distinguish identically named filters, and find scoped results across live search pages. Report conflicting component publication keys and validate organization inventory in compact reports.
- Merge the rolling Version Packages PR to release its changed npm packages and portable artifacts after main CI and the release checks pass. Check registry checksums against the approved packages before resuming an interrupted release.
- Plan independent npm package versions alongside portable releases, including internal workspace dependencies. Version Packages preserves a generated branch when opening its pull request needs a maintainer.
- Generated authoring skills defer to the operator's discovery policy and recommend preflight when scope is uncertain.
- Prepare Version Packages candidates with the upstream Changesets planner. Preserve multiline release notes and update internal npm dependency ranges when required.

## 0.2.1 — 2026-11-26

- First GitHub release under the Seikika name. Toolbox users should update the CLI and connector names, manifest headers, environment variables, and report-action references together. The release includes the portal and report UI, public SDK and package guides, and a mise starter that pins the CLI and workspace connector to the same version.

## 0.2.0 — 2026-11-26

- Build the hosted portal and offline report from Astro and Vue. The report uses the same shared entity and scorecard components as the live portal. Publish the report and UI Storybook with the docs. Embed the Astro builds in Seikika so the binary and offline report can run without a JavaScript build tool.
- Scorecards and rules take a `rationale` and `links`, manifests group kinds with `kindGroups`, a kind may carry a reader-facing `title` (the `sarif` package sets it through `kindTitle`), and every rule has a computed basis (measured or agent-judged). Every package scorecard and rule now says why it exists. The HTML report gains Tracks, kind groups in the catalog, rule pages, Measured and Agent-judged badges wherever a result is shown, and a Compare view that explains its verdict and how it was measured. The markdown report and the ratchet's gate summary mark agent-judged rules with ✦. Links are titled by what they say rather than by a decision id, and the HTML report drops parentheticals that only cite internal ids or doc paths. The overview marks standards at their top level and names a standard that caps the repository level; a level that rests on unrun checks is drawn as provisional everywhere; no page scrolls sideways on a phone. A kind page says why some of its entities are not scored, and the design-audit capture counts WCAG 2.2 rules such as target size.
- Rename the project, CLI, package identifiers, portal manifests, protocol fields, environment

## 0.1.1 - 2026-11-21

### Added

- `packages/pnpm-expo` (0.1.0): `pnpm-workspace` and `expo-app` scorecards for pnpm monorepos and Expo apps (D01M7Y6X38AERPBT0YH1AG5TBRD).
- Workspace connector facts: `jsWorkspace` → `js-workspace` records; `expoApps` globs → `expo-app` records (`packageManager`, linker, mise, frozen CI, EAS, doctor-in-CI).

## 0.1.0 - 2026-11-21

First installable release (D90).

### Added

- Attested per-platform archives and shell/PowerShell installers for `seikika` and the first-party connectors (`github`, `git-files`, `runner`, `workspace`, `scim`).
- Container image workflow (`ghcr.io/<owner>/seikika:<version>`) built from the Linux archives.
- `actions/report` input `seikika-version` to download checksum-verified binaries instead of compiling.
- Repo portal starter (`examples/repo-portal-starter`) and packages (`packages/github-actions`).
- `seikika install` / `seikika doctor` for released executable connectors and declared tools.

### Notes

- M0–M4 are implemented; M5 (actions) and M6 (hosted operator loop) are paused while repo-level value is proven.
- Homebrew, npm and aqua install channels are not shipped in this release.
