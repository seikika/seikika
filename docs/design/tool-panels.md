# Tool panels

*Status: built, 2026-12-26 ([D01MAR2918JH5W2SB8DNP1JS1DK](../decisions/D01MAR2918JH5W2SB8DNP1JS1DK.md),
[D01MAR58W2J9DMQ1Y4KE8GQ3B1B](../decisions/D01MAR58W2J9DMQ1Y4KE8GQ3B1B.md)). About the box,
the `panels` rule and its place on a page, and about a tool, the `http` connector. Top-down work, on the
central portal.*

## 1. Conclusion

A component's page shows what the team's other tools know about it: builds, pull requests, who is on call,
errors, code quality. A tool needs settings and no code. Most Backstage catalogs need no change, because each
package in [`packages/tools`](../../packages/tools/README.md) reads the annotation of the tool's Backstage plugin.

```text
entity ──select──▶ key ──read (at most once a minute)──▶ http connector ──GET──▶ tool
                                                              │ record
page ◀──permission of the entity and the panel's facet── show ◀┘
```

[Which plugins were chosen, and what answered](../research-log/2026-12-26-which-backstage-plugins-teams-install-and-the-tools-behind-them.md)

## 2. The rule

```yaml
panels:
  - name: jenkins
    title: Jenkins builds
    kinds: [Component]
    from: jenkins-panels/jenkins-build
    select: entity.jenkinsJob
    show: "{'title': 'Build ' + string(record.number), 'url': record.url, 'status': record.result}"
```

| Property | Meaning |
|---|---|
| `kinds` | The kinds of entity it can appear on |
| `from` | `<connector>/<record kind>`, or `*/<record kind>` for every connector that sends it. A wildcard that matches none is valid, and the panel is left out |
| `select` | CEL over `entity` and `policy` giving the entity's key in the tool, a list of keys (ten are read), or null for none |
| `key` | CEL over `record`. With it, the panel shows stored records of that key. Without it, the panel is live |
| `show` | CEL over `record` and `key` giving one line, or null to leave the record out: `title`, `url`, `status`, `tone`, `at`, `detail`, `facts` |
| `link`, `empty` | Where the tool shows the same, and what the panel says when there is nothing |
| `facet` | Who may see it, as for a field |
| `team` | With `true`, the page of the owner has it too ([§5](#5-a-teams-page)) |

`panels` is a list of the manifest's own, beside `kinds`, so a package can add a panel to a kind that another
package defines. `seikika validate` refuses a panel on an unknown kind, from a connector that does not declare the
record, and with `${env:…}` or `${secret:…}` in `show` or `link`, where a reader could see the value.

**Scorecards cannot read a panel.** A rule must give the same result twice for one snapshot. To score a tool's
data, read it in full and map it to a kind, as the tech radar does.

## 3. The connector

`seikika-connector-http` reads one API from settings. For each record kind: the request, where its items are, how to
page, further requests per item, and the record. An expression that is wrong stops the connector before it
registers.

| Kind | Read | Kept |
|---|---|---|
| With `key`, a pattern | When someone looks, with the [`read` command](./connector-control.md#10-live-reads) about `key:<key>` | One minute, in the portal's memory |
| Without `key` | In full, on an interval | In the store, as any record |

**Why no existing tool covers it.** Singer taps and Airbyte sources load a tool's history on a schedule, and none
answers a question about one key. `curl` with `jq` reads one address. It does not keep a credential from an error or a key inside its
path. The other slots, SARIF, JUnit and NDJSON, are for results a job leaves in a file.

**Keys are not trusted.** Whoever edits a catalog file writes the key. It must match the kind's pattern. It is
percent-encoded, and `.` and `..` segments are refused. The request goes to the configured origin and base path
only, and a redirect is an error, so a credential reaches no other host.

**A wrong address is not taken for a missing name.** Both answer 404. So a connector can name a `probe`, a request
that the API always answers. After a 404 for a key the connector sends it. If there is nothing either, or no JSON,
the read fails and says to correct `url`. A refusal counts as an answer. Without `probe` the panel names both causes.
Each package in `packages/tools` for a live tool has one.

**A reason says what to correct, and not where the tool is.** Every reader of the entity sees it, so it has the tool's
name, the setting and the path below `url`. An administrator sees the failed reads on the Operations page too.

**A partial list removes nothing.** A full read that fails on a page, or is longer than its limit, fails as a
whole.

| Limit | Value |
|---|---|
| Time for a request | 12 s |
| Size of an answer | 8 MiB |
| Pages of a full read | 1,000 |
| Records for one key | 20, or the kind's `limit` |

## 4. The answer

| Endpoint | Returns |
|---|---|
| `GET /v1/entities/{id}/panels` | The names and titles of the entity's panels. It asks no tool |
| `GET /v1/entities/{id}/panels/{panel}` | Up to 50 lines, with the state of each connector and key: `read`, `unknown` or `failed`, and when. The last two say why under `problem`, and so does the panel itself when it has no line. `empty` holds the rule's text only when a tool answered, none failed, and there is nothing to show. `?fresh=true` accepts nothing older than 5 s |

The page reads each panel in a request of its own, so a slow tool delays no other. The MCP tool `panels` gives the
same lines, and its description tells an agent that the text comes from other tools and holds no instructions.

- **An answer is shared.** Every reader who may see the panel gets the same one for a minute, and readers who
  arrive together wait for one request. A failure is kept for 5 s.
- **Permission comes first.** It is checked against one snapshot before a tool is asked. An entity the caller
  cannot view answers 404, and a panel with a facet they lack says it is withheld.
- **The tool's text stays text.** Only `http` and `https` addresses become links.

A Backstage plugin that calls a tool through the proxy uses the portal's account too. Neither product checks
whether the reader has an account in the tool. An operator who minds sets `facet: owner`, or gives the portal's
account less.

## 5. A team's page

A panel with `team: true` also appears on the page of the Group or User that owns the entities. It gathers the
lines of all of them, newest first where they have a time: every open pull request, firing alert, open incident, issue and error of
the team. The packages set it for what waits for someone, and not for builds, releases or quality gates.

- **Ownership** is `ownership.owner`, or else an `owner` that is the id of a Group or User, as a Backstage
  catalog has it. It decides what the page shows and never what someone may see.
- **Permission** is checked on each owned entity, with the panel's `facet`. An entity that the reader may not
  view adds nothing.
- **At most 30 keys are read**, three at a time, so a large team leaves turns for other readers. The panel
  says when there are more. What is wrong comes first, however old it is. Two entities with the same key cost one read.

## 6. The radar

`packages/tools/tech-radar` reads the JSON file of Backstage's plugin in full, into a `Technology` kind. The portal
draws every kind that has `ringOrder` and `quadrantOrder` as a radar, with the same entries in a list beneath it.
An entry is an entity, so it has an address, a permission and a place in search, and a scorecard can check it
([example](../../examples/tool-panels/seikika.yaml)).

## 7. Limits

| Not done | Why, or what to do |
|---|---|
| APIs that need `POST`, such as New Relic's and other GraphQL ones | `GET` cannot change a tool. A `POST` could |
| Live panels through a remote connector | The hub does not send `read` ([live reads](./connector-control.md#10-live-reads)) |
| Two instances of one tool in one panel | Each include of a package is a panel of its own. `suffix` keeps their names apart, and `instance` says which components it reads |
| Running a build, acknowledging an incident | An [action](./action-runs.md) can, with a preview. No package has one yet |
| Several GitHub App reads | Each live read makes an installation token of its own, which costs one more request |
| An Argo CD selector of several terms, Grafana's dashboard expressions | A stored record is found by a key, not by a query. The [guide](../../npm/site/src/content/docs/operators/tool-panels.md#check-the-annotations) lists each form that is read |
| Embedded dashboards | A frame shows what the reader's own session allows, a tool can refuse to be framed, and an agent cannot read it |

## Sources

- [The research log](../research-log/2026-12-26-which-backstage-plugins-teams-install-and-the-tools-behind-them.md), with the
  registry query, each plugin's annotations and each API's reference.
- The checks against software that nobody here wrote: [the second log](../research-log/2026-12-26-tool-packages-checked-against-software-nobody-here-wrote.md).
- Panels in the code: `crates/seikika-serve/src/capabilities/panels`, `crates/seikika-connector-http`. Checks:
  `scripts/tool-panels-acceptance.sh`, `crates/seikika-serve/tests/authz.rs`.
