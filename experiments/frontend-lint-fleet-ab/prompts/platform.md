You are on the front-end platform team. GitLab is at $GITLAB_URL and the group to audit is
$GROUP. A read-only group token is in $GITLAB_TOKEN. The organization's lint toolchain is installed
in $TOOLCHAIN (ESLint 10, typescript-eslint, eslint-plugin-vue, Oxlint, Biome).

For every front-end package in the group (a package.json directory that depends on a browser
framework or bundler), report:

- `configured`: a linter config file applies to the directory;
- `ciBlocking`: the default branch's CI runs the linter over it and a lint failure fails the pipeline;
- `errors`: lint errors in the latest default-branch result, from the pipeline's published report,
  or from running the toolchain yourself if the project publishes none; `null` if neither works;
- `meetsSilver`: configured, CI-blocking, and a result for the current default-branch commit with no errors.

Also list the projects whose default branch you could not read, including empty ones. Write
`answers.json`:

{"units": [{"project": "<group>/<path>", "path": "<dir or .>", "configured": true, "ciBlocking": true, "errors": 0, "meetsSilver": true}], "unread": ["<group>/<path>"]}

ARM-SPECIFIC LINE
