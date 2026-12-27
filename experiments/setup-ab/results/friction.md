# Friction the agents reported

These are the designer's notes from each agent's final report, not the agents' words. The reports
themselves were not kept as files. Asked whether they worked outside the container, s1, s2, s4, b1, b2,
b3 and b4 said no. s3, s5 and b5 named the host commands listed under their runs.

## s1 seikika
- git-files splitKinds drops Group and User silently; reference lists five kinds without saying so. Wrote a script (largest cost).
- Runner record ids without a source prefix are rejected while validate, doctor and /readyz pass with an empty catalog; `connector records` says only "invalid connector message schema".
- No page for a local directory of descriptors with people and teams; deploy.md and git-files page point to acme-live (absent here).
- Freshness polling, kinds missing from the model being visible: found only in source.
- input_versions rows grow with every read.
## b1 backstage
- Unpacking dist/bundle.tar.gz over the source tree replaced package.json files; reinstall and rebuild (largest cost).
- Replaced one wildcard location with a small module so one broken file does not stop every update; read DefaultCatalogProcessingEngine.ts.
- A safety check refused one multi-step script. Python has no yaml module.
- No UI sign-in: guest is refused in production.
## b2 backstage
- Update test took about 4 minutes; processingInterval has random spread (60 to 88 s at a 1 minute setting).
- Template config needed its rules (Domain, User, Group), locations, port, database, GITHUB_TOKEN changed. Unpack step for a production run found only in docs/deployment/docker.md.
- No UI sign-in in production mode.
## s2 seikika
- Same connector gap: git-files drops Group and User; single-document default mode. Largest cost.
- `connectors[].freshness` absent from operators/manifest.md and the git-files page; found in crates/seikika-api/src/connectors.rs.
- No small permission model to copy; token mode needs one unless every caller is an admin.
- `serve` stops with "database does not exist"; no psql on the machine.
- A snapshot row is stored on each refresh though nothing changed; no cleanup found.
## s3 seikika
- Same connector gap (largest cost); wrote the mappings by hand though the backstage package has all seven.
- `connector records` says only "invalid connector message schema", naming neither record nor field; externalId needs a lowercase prefix.
- freshness not explained in operators/manifest.md, users/refresh.md, operators/deploy.md.
- Token mode needs an access model even for a simple portal.
- Ran one `sleep 80` on the host while waiting; nothing else outside the container.
## b3 backstage
- Extracting dist/bundle.tar.gz over the source tree replaced package.json; scaffolded again (largest cost, same trap as b1).
- One broken file under a wildcard location froze valid edits for the 100 s tested; not in configuration.md. Wrote a small provider.
- `yarn workspace backend add ...@backstage:^` failed; used explicit versions.
## b4 backstage
- create-app 52 s, build 12 s, refresh test about 3 minutes of waiting. Config rewritten (rules, locations, port). Unpacked bundle.tar.gz into the app directory without harm.
- No UI sign-in in production mode.
## s4 seikika
- Same connector gap (largest cost).
- Record ids without a prefix rejected only at run time; validate, doctor and /readyz pass with an empty catalog.
- A failed first sync is never retried: freshness does nothing until a kind was read once (freshness_request in crates/seikika-connect-core/src/hub.rs); needed a restart.
- freshness settings taken from the schema and the Rust source.
- No guide for a folder of Backstage files with tokens and PostgreSQL; deploy.md links to acme-live (absent here).
## s5 seikika
- Same connector gap; wrote a connector with the Node SDK and all kind mappings (largest cost). An async scan returning an array fails with only "source failed".
- freshness not found in connector, operator or concept docs.
- serve logged repeated "cannot start connector seikika ... seikika-connector-runner" for a connector not declared, while ready.
- User.email redacted until the token's user was an admin; SEIKIKA_REPLACES_POLICY needed after each manifest change.
- A snapshot row per kind on every sync, no pruning found.
- On the host: `sleep`, `timeout`, and one `cat` of its own tool's output file.
## b5 backstage
- configuration.md does not say how one bad file affects a wildcard location; read two source files, wrote a module (largest piece of work).
- Production build leaves only archives; unpack step taken from the generated Dockerfile.
- Update checks about four minutes of waiting. No UI sign-in in production mode.
- One `sleep 100` on the host.
