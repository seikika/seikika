// What each action that reaches outside would send, and what it returns after a first successful run.
// The files and outputs follow the module sources of the versions in engine/package.json. Unpredictable
// values are fixed: commit hashes are zeros, numbers are 1.

import { cpSync, existsSync, mkdirSync, rmSync } from "node:fs";
import { join, posix } from "node:path";
import { byPath } from "./listing.mjs";
import { COMMIT, NOW } from "./world.mjs";

const RUN = 1;
const EXISTING_BRANCH = "main"; // The default branch of a repository that already exists.

export function makeOutside({ node, backendApi, Git, isomorphicGit, fs, integrations, contents, temporary }) {
  const target = (input) => node.parseRepoUrl(input.repoUrl, integrations);
  let copies = 0;

  /** The files of `git init && git add .` in the source directory: Backstage's own git, on a copy. */
  async function committed(ctx, sourcePath) {
    const source = node.getRepoSourceDirectory(ctx.workspacePath, sourcePath);
    const copy = join(temporary, `publish-${++copies}`);
    mkdirSync(copy, { recursive: true });
    if (existsSync(source))
      cpSync(source, copy, { recursive: true, verbatimSymlinks: true, filter: (path) => !/(^|\/)\.git$/.test(path.slice(source.length)) });
    const git = Git.fromAuth({ username: "x", password: "x" });
    await git.init({ dir: copy, defaultBranch: "main" });
    await git.add({ dir: copy, filepath: "." });
    const staged = new Set(await isomorphicGit.listFiles({ fs, dir: copy }));
    const files = contents.tree(copy).filter((f) => staged.has(f.path));
    rmSync(copy, { recursive: true });
    return files;
  }

  /** The files that a pull or merge request carries: Backstage's own serializer, which reads .gitignore. */
  async function serialized(root, targetPath, removed) {
    const files = (await node.serializeDirectoryContents(root, { gitignore: true })).map((file) => {
      const path = targetPath ? posix.join(targetPath, file.path) : file.path;
      return file.symlink ? { path, link: file.content.toString() } : contents.entry(path, file.executable, file.content);
    });
    const deleted = (removed ?? []).map((path) => ({ path: targetPath ? posix.join(targetPath, path) : path, deleted: true }));
    const gone = new Set(deleted.map((f) => f.path));
    return [...files.filter((f) => !gone.has(f.path)), ...deleted].sort(byPath);
  }

  const inside = (ctx, path) => (path ? backendApi.resolveSafeChildPath(ctx.workspacePath, path) : ctx.workspacePath);
  const everything = (ctx) => serialized(ctx.workspacePath);
  const assertTarget = (path, label = "targetPath") => {
    if (path && (path.startsWith("/") || path.split("/").includes("..")))
      throw new Error(`Invalid ${label} '${path}': must be a relative path within the target repository, without '..' segments`);
  };
  const need = (value, message) => {
    if (!value) throw new Error(message);
    return value;
  };

  const github = (input) => {
    const { host, owner, repo } = target(input);
    need(owner, "Invalid repository owner provided in repoUrl");
    return { owner, repo, web: `https://${host}/${owner}/${repo}` };
  };
  const gitlab = (input) => {
    const { host, owner, repo, project } = target(input);
    need(integrations.gitlab.byHost(host), `No matching integration configuration for host ${host}, please check your integrations config`);
    return { host, id: project || `${owner}/${repo}`, web: `https://${host}/${project || `${owner}/${repo}`}` };
  };
  /** The actions about issues, pipelines and tokens only read the host, and name the project by its id. */
  const gitlabHost = (input) => {
    const { host, searchParams } = new URL(`https://${input.repoUrl}`);
    need(integrations.gitlab.byHost(host), `No matching integration configuration for host ${host}, please check your integrations config`);
    const [owner, repo] = [searchParams.get("owner"), searchParams.get("repo")];
    return { host, web: `https://${host}/${owner && repo ? `${owner}/${repo}` : `projects/${input.projectId}`}` };
  };
  /** Where a later catalog:register finds the files: every URL form of the branch they are on. */
  const published = (files, web, branch, raw = [`${web}/blob/${branch}/`, `${web}/tree/${branch}/`, `${web}/raw/${branch}/`, `${web}/edit/${branch}/`]) => ({ files, roots: raw });
  const quiet = (input) => {
    github(input);
    return {};
  };

  return {
    "publish:github": async (ctx) => {
      const { web } = github(ctx.input);
      const branch = ctx.input.defaultBranch ?? "main";
      return {
        ...published(await committed(ctx, ctx.input.sourcePath), web, branch),
        output: { commitHash: COMMIT, remoteUrl: `${web}.git`, repoContentsUrl: `${web}/blob/${branch}` },
      };
    },
    "publish:github:pull-request": async (ctx) => {
      const { input } = ctx;
      assertTarget(input.targetPath);
      (input.filesToDelete ?? []).forEach((f) => assertTarget(f, "filesToDelete entry"));
      const { web } = github(input);
      const files = await serialized(inside(ctx, input.sourcePath), input.targetPath, input.filesToDelete);
      if (input.createWhenEmpty === false && !files.length) return { files };
      return {
        ...published(files, web, input.branchName),
        output: { targetBranchName: input.targetBranchName || EXISTING_BRANCH, remoteUrl: `${web}/pull/${RUN}`, pullRequestNumber: RUN },
      };
    },
    "github:repo:create": (ctx) => ({ output: { remoteUrl: `${github(ctx.input).web}.git` } }),
    "github:repo:push": async (ctx) => {
      const { web } = github(ctx.input);
      const branch = ctx.input.defaultBranch ?? "main";
      return {
        ...published(await committed(ctx, ctx.input.sourcePath), web, branch),
        output: { remoteUrl: `${web}.git`, repoContentsUrl: `${web}/blob/${branch}`, commitHash: COMMIT },
      };
    },
    "github:actions:dispatch": ({ input }) => {
      const { owner, repo, web } = github(input);
      if (!input.returnWorkflowRunDetails) return {};
      const host = new URL(web).host;
      const api = host === "github.com" ? "https://api.github.com" : `https://${host}/api/v3`;
      return { output: { workflowRunId: RUN, workflowRunUrl: `${api}/repos/${owner}/${repo}/actions/runs/${RUN}`, workflowRunHtmlUrl: `${web}/actions/runs/${RUN}` } };
    },
    "github:issues:create": ({ input }) => ({ output: { issueUrl: `${github(input).web}/issues/${RUN}`, issueNumber: RUN } }),
    "github:deployKey:create": ({ input }) => {
      github(input);
      return { output: { privateKeySecretName: input.privateKeySecretName ?? `${input.deployKeyName.split(" ").join("_").toUpperCase()}_PRIVATE_KEY` } };
    },
    "github:repo:rulesets:create": ({ input }) => {
      github(input);
      return { output: { id: RUN } };
    },
    ...Object.fromEntries(["github:autolinks:create", "github:branch-protection:create", "github:environment:create", "github:issues:label",
      "github:pages:enable", "github:webhook"].map((id) => [id, ({ input }) => quiet(input)])),

    "publish:gitlab": async (ctx) => {
      const { input } = ctx;
      const { host, owner, repo } = target(input);
      need(owner, `No owner provided for host: ${host}, and repo ${repo}`);
      const { web } = gitlab(input);
      const branch = input.defaultBranch ?? "master";
      const skip = input.sourcePath === false;
      const files = skip ? undefined : await committed(ctx, typeof input.sourcePath === "boolean" ? undefined : input.sourcePath);
      return {
        ...(files ? published(files, `${web}/-`, branch) : {}),
        output: { ...(skip ? {} : { commitHash: COMMIT }), remoteUrl: web, repoContentsUrl: `${web}/-/blob/${branch}`, projectId: RUN, created: true },
      };
    },
    "publish:gitlab:merge-request": async (ctx) => {
      const { input } = ctx;
      assertTarget(input.targetPath);
      const { id, web } = gitlab(input);
      const files = await serialized(inside(ctx, input.sourcePath || input.targetPath), input.targetPath);
      return {
        ...published(input.commitAction === "skip" ? [] : files, `${web}/-`, input.branchName),
        output: { projectid: id, targetBranchName: input.targetBranchName || EXISTING_BRANCH, projectPath: id, mergeRequestUrl: `${web}/-/merge_requests/${RUN}` },
      };
    },
    "gitlab:repo:push": async (ctx) => {
      const { input } = ctx;
      assertTarget(input.targetPath);
      const { id, web } = gitlab(input);
      const files = input.commitAction === "skip" ? [] : await serialized(inside(ctx, input.sourcePath), input.targetPath);
      const commit = files.length || input.allowEmpty ? { commitHash: COMMIT } : {};
      return { ...published(files, `${web}/-`, input.branchName), output: { projectid: id, projectPath: id, ...commit } };
    },
    "gitlab:group:ensureExists": ({ input }) => {
      gitlabHost(input);
      return input.path?.length ? { output: { groupId: RUN } } : {};
    },
    "gitlab:group:access": ({ input }) => {
      need(input.userIds?.length || input.groupIds?.length, "At least one of userIds or groupIds must be provided and non-empty");
      gitlabHost(input);
      const levels = { "no access": 0, minimal: 5, guest: 10, planner: 15, reporter: 20, developer: 30, maintainer: 40, owner: 50 };
      const level = input.accessLevel ?? 30;
      return {
        output: {
          path: input.path,
          ...(input.userIds?.length ? { userIds: input.userIds } : {}),
          ...(input.groupIds?.length ? { groupIds: input.groupIds } : {}),
          ...((input.action ?? "add") === "add" ? { accessLevel: levels[String(level).toLowerCase()] ?? level } : {}),
        },
      };
    },
    "gitlab:group:migrate": ({ input }) => {
      const { host, owner, repo } = target({ repoUrl: input.destinationUrl });
      need(owner, "Failed to determine target repository to migrate to. Make sure destinationUrl matches the format 'gitlab.myorg.com?repo=project_name&owner=group_name'");
      return { output: { importedRepoUrl: `${host}/${owner}/${repo}`, migrationId: RUN } };
    },
    "gitlab:issues:create": ({ input }) => ({ output: { issueId: RUN, issueUrl: `${gitlabHost(input).web}/-/issues/${RUN}`, issueIid: RUN } }),
    "gitlab:issue:edit": ({ input }) => ({
      output: { issueId: RUN, projectId: input.projectId, issueUrl: `${gitlabHost(input).web}/-/issues/${input.issueIid}`, issueIid: input.issueIid, title: input.title ?? "sample", state: "opened", updatedAt: NOW },
    }),
    "gitlab:pipeline:trigger": ({ input }) => ({ output: { pipelineUrl: `${gitlabHost(input).web}/-/pipelines/${RUN}` } }),
    "gitlab:projectAccessToken:create": ({ input }) => {
      gitlabHost(input);
      return { output: input.variableKey ? { variableKey: input.variableKey } : { access_token: "project-access-token" } };
    },
    "gitlab:projectDeployToken:create": ({ input }) => {
      gitlabHost(input);
      need(input.scopes.length, `Could not create token for project "${input.projectId}": scopes cannot be empty.`);
      return { output: { ...(input.variableKey ? { variableKey: input.variableKey } : { deploy_token: "project-deploy-token" }), user: input.username ?? `gitlab+deploy-token-${RUN}` } };
    },
    "gitlab:projectVariable:create": ({ input }) => {
      gitlabHost(input);
      return {};
    },
    "gitlab:user:info": ({ input }) => {
      const { host } = gitlabHost(input);
      return { output: { id: input.userId ?? RUN, username: "ann", name: "Ann Lee", state: "active", webUrl: `https://${host}/ann`, email: "ann@acme.example" } };
    },

    "publish:azure": async (ctx) => {
      const { host, organization, project, repo } = target(ctx.input);
      need(organization, `Invalid URL provider was included in the repo URL to create ${ctx.input.repoUrl}, missing organization`);
      const web = `https://${host}/${organization}/${encodeURIComponent(project)}/_git/${encodeURIComponent(repo)}`;
      const files = await committed(ctx, ctx.input.sourcePath);
      return {
        ...published(files, web, "", [`${web}?path=/`, `${web}?path=`]),
        output: { commitHash: COMMIT, remoteUrl: web, repoContentsUrl: web, repositoryId: "00000000-0000-4000-8000-000000000002" },
      };
    },
    "publish:bitbucketCloud": async (ctx) => {
      const { host, workspace, project, repo } = target(ctx.input);
      need(workspace && project, `Invalid URL provider was included in the repo URL to create ${ctx.input.repoUrl}, missing workspace or project`);
      const web = `https://${host}/${workspace}/${repo}`;
      const branch = ctx.input.defaultBranch ?? "master";
      return {
        ...published(await committed(ctx, ctx.input.sourcePath), web, branch, [`${web}/src/${branch}/`]),
        output: { commitHash: COMMIT, remoteUrl: `${web}.git`, repoContentsUrl: `${web}/src/${branch}` },
      };
    },
    "publish:bitbucketCloud:pull-request": async (ctx) => {
      const { host, workspace, repo } = target(ctx.input);
      need(workspace, `Invalid URL provider was included in the repo URL to create ${ctx.input.repoUrl}, missing workspace`);
      return { files: await everything(ctx), output: { pullRequestUrl: `https://${host}/${workspace}/${repo}/pull-requests/${RUN}` } };
    },
    "publish:bitbucketServer": async (ctx) => {
      const { host, project, repo } = target(ctx.input);
      const web = `https://${host}/projects/${project}/repos/${repo}/browse`;
      return {
        ...published(await committed(ctx, ctx.input.sourcePath), web, "", [`${web}/`]),
        output: { commitHash: COMMIT, remoteUrl: `https://${host}/scm/${project}/${repo}.git`, repoContentsUrl: web },
      };
    },
    "publish:bitbucketServer:pull-request": async (ctx) => {
      const { host, project, repo } = target(ctx.input);
      return { files: await everything(ctx), output: { pullRequestUrl: `https://${host}/projects/${project}/repos/${repo}/pull-requests/${RUN}` } };
    },
    "publish:gitea": async (ctx) => {
      const { host, owner, repo } = target(ctx.input);
      const integration = need(integrations.gitea.byHost(host), `No matching integration configuration for host ${host}, please check your integrations config`);
      const web = `${integration.config.baseUrl}/${owner}/${repo}`;
      const branch = ctx.input.defaultBranch ?? "main";
      return {
        ...published(await committed(ctx, ctx.input.sourcePath), web, branch, [`${web}/src/branch/${branch}/`]),
        output: { remoteUrl: `${web}.git`, commitHash: COMMIT, repoContentsUrl: `${web}/src/branch/${branch}/` },
      };
    },
    "publish:gerrit": async (ctx) => {
      const { host, repo, workspace } = target(ctx.input);
      const { config } = need(integrations.gerrit.byHost(host), `No matching integration configuration for host ${host}, please check your integrations config`);
      need(workspace, `Invalid URL provider was included in the repo URL to create ${ctx.input.repoUrl}, missing workspace`);
      const branch = ctx.input.defaultBranch ?? "master";
      const web = `${config.gitilesBaseUrl}/${repo}/+/refs/heads/${branch}`;
      return {
        ...published(await committed(ctx, ctx.input.sourcePath), web, branch, [`${web}/`]),
        output: { remoteUrl: `${config.cloneUrl}/a/${repo}`, commitHash: COMMIT, repoContentsUrl: web },
      };
    },
    "publish:gerrit:review": async (ctx) => {
      const { host, repo } = target(ctx.input);
      const { config } = need(integrations.gerrit.byHost(host), `No matching integration configuration for host ${host}, please check your integrations config`);
      const branch = ctx.input.branch ?? "master";
      return {
        files: await committed(ctx, ctx.input.sourcePath),
        output: { repoContentsUrl: `${config.gitilesBaseUrl}/${repo}/+/refs/heads/${branch}`, reviewUrl: `${config.baseUrl}/#/q/I${COMMIT}` },
      };
    },
    "bitbucket:pipelines:run": ({ input }) => {
      const web = `https://bitbucket.org/${input.workspace}/${input.repo_slug}`;
      return { output: { buildNumber: RUN, repoUrl: web, pipelinesUrl: `${web}/pipelines` } };
    },
    "bitbucketCloud:branchRestriction:create": () => ({ output: { statusCode: 201, json: "{}" } }),
    "notification:send": () => ({}),
    // Roadie's request action, answered by a service that has nothing to say.
    "http:backstage:request": () => ({ output: { code: 200, headers: {}, body: {} } }),
  };
}
