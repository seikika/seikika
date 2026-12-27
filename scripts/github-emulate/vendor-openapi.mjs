// Write github-openapi.json: the part of GitHub's published REST description that the connector
// calls, without its prose. The description is MIT licensed and comes from the npm package
// @octokit/openapi, which GitHub's SDK is generated from.
//   npm install --prefix DIR --ignore-scripts @octokit/openapi@VERSION
//   node vendor-openapi.mjs DIR/node_modules/@octokit/openapi
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

/** Every documented call of the connector. */
const OPERATIONS = `
delete /repos/{owner}/{repo}/git/refs/{ref}
get /app/installations/{installation_id}
get /apps/{app_slug}
get /orgs/{org}/installation
get /orgs/{org}/installations
get /orgs/{org}/repos
get /orgs/{org}/teams/{team_slug}
get /repos/{owner}/{repo}
get /repos/{owner}/{repo}/actions/secrets/public-key
get /repos/{owner}/{repo}/actions/workflows
get /repos/{owner}/{repo}/actions/workflows/{workflow_id}
get /repos/{owner}/{repo}/actions/workflows/{workflow_id}/runs
get /repos/{owner}/{repo}/branches/{branch}
get /repos/{owner}/{repo}/collaborators
get /repos/{owner}/{repo}/commits/{ref}
get /repos/{owner}/{repo}/contents/{path}
get /repos/{owner}/{repo}/environments/{environment_name}/secrets/public-key
get /repos/{owner}/{repo}/git/blobs/{file_sha}
get /repos/{owner}/{repo}/git/ref/{ref}
get /repos/{owner}/{repo}/git/trees/{tree_sha}
get /repos/{owner}/{repo}/pulls
get /user/installations/{installation_id}/repositories
get /users/{username}
patch /repos/{owner}/{repo}
patch /repos/{owner}/{repo}/git/refs/{ref}
patch /repos/{owner}/{repo}/pulls/{pull_number}
post /app/installations/{installation_id}/access_tokens
post /orgs/{org}/repos
post /repos/{owner}/{repo}/actions/variables
post /repos/{owner}/{repo}/actions/workflows/{workflow_id}/dispatches
post /repos/{owner}/{repo}/branches/{branch}/protection/required_signatures
post /repos/{owner}/{repo}/environments/{environment_name}/deployment-branch-policies
post /repos/{owner}/{repo}/environments/{environment_name}/variables
post /repos/{owner}/{repo}/git/blobs
post /repos/{owner}/{repo}/git/commits
post /repos/{owner}/{repo}/git/refs
post /repos/{owner}/{repo}/git/trees
post /repos/{owner}/{repo}/hooks
post /repos/{owner}/{repo}/issues
post /repos/{owner}/{repo}/issues/{issue_number}/assignees
post /repos/{owner}/{repo}/issues/{issue_number}/labels
post /repos/{owner}/{repo}/pulls
post /repos/{owner}/{repo}/pulls/{pull_number}/requested_reviewers
put /orgs/{org}/teams/{team_slug}/repos/{owner}/{repo}
put /repos/{owner}/{repo}/actions/oidc/customization/sub
put /repos/{owner}/{repo}/actions/secrets/{secret_name}
put /repos/{owner}/{repo}/branches/{branch}/protection
put /repos/{owner}/{repo}/collaborators/{username}
put /repos/{owner}/{repo}/environments/{environment_name}
put /repos/{owner}/{repo}/environments/{environment_name}/secrets/{secret_name}
put /repos/{owner}/{repo}/topics
`.trim().split('\n').map((line) => line.split(' '));
const PROSE = new Set(['description', 'summary', 'externalDocs', 'tags', 'operationId', 'x-github', 'example']);

const source = process.argv[2];
const { version } = JSON.parse(await readFile(join(source, 'package.json'), 'utf8'));
const api = JSON.parse(await readFile(join(source, 'generated/api.github.com.json'), 'utf8'));
const out = { source: `@octokit/openapi ${version}, api.github.com`, license: 'MIT', paths: {}, components: {} };

const at = (root, ref) => ref.slice(2).split('/').reduce((node, key) => node[key], root);

/** Copy a node without its prose, and bring along whatever it refers to. `names` is true where
 * the keys are names chosen by the API, such as a property called `description`. */
function copy(node, names = false) {
  if (Array.isArray(node)) return node.map((item) => copy(item));
  if (node === null || typeof node !== 'object') return node;
  if (typeof node.$ref === 'string') bring(node.$ref);
  return Object.fromEntries(Object.entries(node)
    .filter(([key]) => names || !PROSE.has(key))
    .map(([key, value]) => (key === 'value' ? [key, value] : [key, copy(value, !names && key === 'properties')])));
}

function bring(ref) {
  const [, , section, name] = ref.split('/');
  const target = (out.components[section] ??= {});
  if (name in target) return;
  target[name] = {}; // a schema can refer to itself
  target[name] = copy(at(api, ref));
}

for (const [method, path] of OPERATIONS) {
  const operation = api.paths[path]?.[method];
  if (!operation) throw new Error(`GitHub no longer describes ${method} ${path}`);
  (out.paths[path] ??= {})[method] = copy(operation);
}
await writeFile(new URL('github-openapi.json', import.meta.url), `${JSON.stringify(out)}\n`);
