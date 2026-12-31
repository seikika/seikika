---
"seikika": minor
---

A portal over catalog files takes less work to set up and to check.

- `seikika verify --sources` reads the sources where it runs and compares every entity and field with what the portal serves. A token with `--scope read` is enough for it. `--url` now defaults to `SEIKIKA_URL` or `http://127.0.0.1:8080`. The check that strangers are refused also tries a made-up token and the headers in which proxies name a person.
- `seikika init --from-catalog` turns on documentation for components with `backstage.io/techdocs-ref: dir:.` and writes a commented line for each tool that the catalog files name, such as GitHub, Jira or PagerDuty. `seikika catalog draft` adds the annotations for GitHub, GitLab and a `docs` folder. Plain `seikika init` says which command makes a service catalog.
- After a crash, `seikika serve --detach` has its connectors back in about two seconds instead of eight. It also says where the portal keeps its data.
- `seikika serve --stop` no longer stops another portal with the same name on one machine. It names the directory of the one that runs, and `--detach` does too.
- `seikika` no longer has to be on the `PATH` for a portal to describe itself. Before, a server that was started by its full path logged `cannot run seikika` again and again.
- A portal whose catalog files define no groups or users no longer shows failed reads for them.
- The log has no line for each page file that is served. An address such as `/openapi.json` that does not exist answers 404 instead of a page, and an unknown address in the browser is named.
- **Your teams** no longer counts groups and people as entities without an owner.
