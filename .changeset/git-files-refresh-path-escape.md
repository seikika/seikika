---
"seikika": patch
---

A refresh of the `git-files` connector reads only the configured files of the checkout or of the org's repositories. Before, a refresh id such as `git:acme/../secret.yaml`, `git:acme/web/../../etc/hostname` or `git:acme/web//etc/hostname` read a file outside the checkout root, or in GitHub mode a URL that normalises to another repository, and emitted its content or its presence. An action's `refresh.ids` can carry run inputs, so a value typed into an action could reach that read. Now an id whose repository or path has an empty, `.` or `..` segment, a `\`, `%`, `?` or `#`, or whose path is not one of the connector's `paths` (or `files`, for a `file` record) is answered `not_found`. Resync is unchanged.
