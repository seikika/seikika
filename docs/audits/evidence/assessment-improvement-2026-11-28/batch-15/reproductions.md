# Batch 15 reproductions

These checks ran at e8bcf527. The session archive retains the command inputs, tool versions and raw results.

## Ruff selection

Run the pinned Ruff 0.14.0 on the same maintained-file globs used by the self-portal.

```sh
ruff check --no-cache --ignore-noqa --output-format json scripts/*.py examples/reference-portal/tools/*.py examples/acme-live/deploy/*.py
ruff check --no-cache --ignore-noqa --select S602,S310,B --output-format json scripts/*.py examples/reference-portal/tools/*.py examples/acme-live/deploy/*.py
```

The committed policy returned zero findings on the 19 input files. The expanded selection returned one S602, seven S310 and three B007 findings. The historical assessment reports six S310 findings on its earlier tree.

## Sidebar detection

Set the workspace connector configuration to a temporary root, with `lastChange` false and `pages` set to `["npm/site/src/content/docs/**/*.md"]`. Create `npm/site/src/content/docs/concepts/catalog.md` with front matter containing `title: Catalog`. With each of the following source snippets in `npm/site/astro.config.mjs`, send a stdio resync command for `site-page` and inspect `data.inSidebar` in the resulting record.

| Config | Observed `inSidebar` |
|---|---|
| `sidebar: [{ slug: 'concepts/catalog' }]` | true |
| Sidebar containing only a comment line with that slug | false |
| `customLabel: 'concepts/catalog',` followed by `sidebar: [],` | true |
| `sidebar: [],` | false |

The comment regression is fixed. An unrelated configuration property can still supply a false positive.
