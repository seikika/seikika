Before changing a package manager, read the team's rollout scope, effective date and exceptions.
Check which projects are members of the workspace and which CI jobs own their installs. An
independent npm project or approved Bun job can remain outside that scope.

The workspace scorecard applies to the root catalog entity, `js-workspace:.`. Look it up with
`seikika skills preflight --entity js-workspace:. --portal PORTAL`, using the consuming portal path.

Pin the workspace's pnpm version, declare its members, create the root pnpm lockfile with that
version, and have the in-scope CI job use a frozen install. If the repository uses Mise, have the
local and CI paths call the same named task where the team has adopted that convention. Remove
superseded install state only for the migrated workspace.

Run the frozen install and execute a test that imports a workspace dependency from a real consumer.
The presence of a lockfile or a successful lint rule leaves dependency resolution unverified.
Compare the changed files and workflow steps with the rollout scope. Record the failed install or
resolution result when the available tools cannot verify it. [pnpm install](https://pnpm.io/cli/install)
