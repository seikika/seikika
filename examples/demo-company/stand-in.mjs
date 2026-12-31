// What the made-up company's GitHub and PagerDuty answer. It only answers reads, so nothing that a
// visitor does can create a repository. `answer` is a plain request handler: serve.mjs runs it on
// this machine, and a Worker can run the same function.
import { createHash } from 'node:crypto';

const org = 'acme';
const teams = ['payments', 'checkout', 'storefront', 'fulfilment', 'platform', 'data'];
const people = {
  payments: ['Ada Okafor', 'Marek Nowak'], checkout: ['Priya Raman', 'Jonas Lind'],
  storefront: ['Noor Haddad', 'Ben Carter'], fulfilment: ['Ines Duarte', 'Oskar Berg'],
  platform: ['Grace Muller', 'Dev Patel'], data: ['Lena Fischer', 'Omar Aziz'],
};
const changes = [
  'Retry when the database restarts', 'Update dependencies', 'Log the order number with each error',
  'Return 422 for an empty body', 'Remove the old health check', 'Add an index for the list page',
  'Explain the limits in the README', 'Shorten the timeout to two seconds',
];
/** Repositories whose newest build on the main branch failed, and the change that broke it. */
const broken = { pricing: 'Round tax per line', recommendations: 'Try the new model' };
const minute = 60_000;
const hash = (text) => createHash('sha1').update(text).digest('hex');
const number = (text, below) => parseInt(hash(text).slice(0, 8), 16) % below;
const web = 'https://github.acme.example';
const pick = (list, seed) => list[number(seed, list.length)];
const everyone = Object.values(people).flat().map((name) => name.split(' ')[0].toLowerCase());

/** The number of a repository's newest pull request. */
const newest = (repository) => 60 + number(`${repository}/newest`, 700);

function runs(repository, now, branch) {
  return Array.from({ length: 6 }, (_, i) => {
    // The newest build, and every other one, is of the main branch.
    const own = i % 2 === 1 && `change-${newest(repository) - i * 7}`;
    const seed = `${repository}/${i}`;
    const failed = i === 0 ? repository in broken : i === 3 && number(seed, 3) === 0;
    const at = now - (18 + number(repository, 200)) * minute - i * (290 + number(seed, 900)) * minute;
    return {
      display_title: i === 0 && failed ? broken[repository] : pick(changes, seed),
      name: 'Build and test', html_url: `${web}/${org}/${repository}/actions/runs/${1200 - i}`,
      status: 'completed', conclusion: failed ? 'failure' : 'success', head_branch: own || 'main', event: own ? 'pull_request' : 'push',
      run_started_at: new Date(at).toISOString(), actor: { login: pick(everyone, seed) },
    };
  }).filter((run) => !branch || run.head_branch === branch);
}

function pulls(repository, now) {
  return Array.from({ length: number(repository, 3) }, (_, i) => ({
    number: newest(repository) - i * 7, title: pick(changes, `${repository}/pull/${i}`), draft: i === 1,
    html_url: `${web}/${org}/${repository}/pull/${newest(repository) - i * 7}`,
    updated_at: new Date(now - (90 + number(`${repository}/at/${i}`, 4000)) * minute).toISOString(),
    user: { login: pick(everyone, `${repository}/by/${i}`) }, base: { ref: 'main' },
    requested_reviewers: i === 0 ? [{}] : [], requested_teams: [],
  }));
}

function releases(repository, now) {
  return Array.from({ length: 2 }, (_, i) => {
    const tag = `v${2 + number(repository, 4)}.${9 - i}.0`;
    return {
      tag_name: tag, name: tag, html_url: `${web}/${org}/${repository}/releases/tag/${tag}`,
      prerelease: false, draft: false, published_at: new Date(now - (3 + i * 13) * 1440 * minute).toISOString(),
    };
  });
}

function github(path, search, files, repositories, clock) {
  // Builds keep their times all day.
  const now = clock - (clock % (1440 * minute));
  const commit = hash(files.map((file) => file.path + file.content).join('\0'));
  const [, owner, repository, rest = ''] = path.match(/^\/repos\/([^/]+)\/([^/]+)\/?(.*)$/) ?? [];
  if (path === `/orgs/${org}/repos`) return [];
  const team = path.match(/^\/orgs\/acme\/teams\/([^/]+)$/)?.[1];
  if (team) return teams.includes(team) ? { slug: team } : undefined;
  if (owner !== org) return undefined;
  if (repository === 'service-template') {
    if (rest === '') return { name: repository, default_branch: 'main' };
    if (rest.startsWith('commits/')) return { sha: commit };
    if (rest.startsWith('git/trees/')) {
      return { sha: commit, truncated: false, tree: files.map((file) => ({
        path: file.path, mode: '100644', type: 'blob', size: Buffer.byteLength(file.content), sha: hash(file.path),
      })) };
    }
    const file = files.find(({ path: name }) => rest === `git/blobs/${hash(name)}`);
    return file && { encoding: 'base64', content: Buffer.from(file.content).toString('base64') };
  }
  if (!repositories.includes(repository)) return undefined;
  if (rest === '') return { name: repository, default_branch: 'main' };
  if (rest === 'actions/runs') return { workflow_runs: runs(repository, now, search.get('branch')) };
  if (rest === 'pulls') return pulls(repository, now);
  if (rest === 'releases') return releases(repository, now);
  return undefined;
}

function pagerduty(path, search, now) {
  // A service's ID is `P` and the first letters of its team.
  const service = path.match(/^\/services\/P([A-Z]+)$/)?.[1];
  if (service) return { service: { escalation_policy: { id: service } } };
  if (path === '/oncalls') {
    const id = search.get('escalation_policy_ids[]') ?? '';
    const team = teams.find((name) => name.toUpperCase().startsWith(id));
    if (!team) return undefined;
    const monday = new Date(now);
    monday.setUTCHours(8, 0, 0, 0);
    monday.setUTCDate(monday.getUTCDate() + ((8 - monday.getUTCDay()) % 7 || 7));
    return { oncalls: people[team].map((name, i) => ({
      escalation_level: i + 1, user: { summary: name, html_url: `https://pagerduty.acme.example/users/${name.split(' ')[0].toLowerCase()}` },
      end: monday.toISOString(), schedule: { summary: `${team}, week by week` }, escalation_policy: { summary: team },
    })) };
  }
  if (path === '/incidents') {
    return { incidents: search.get('service_ids[]') !== 'PCHECK' ? [] : [{
      title: 'Prices are slow to load', incident_number: 318, status: 'acknowledged', urgency: 'low',
      html_url: 'https://pagerduty.acme.example/incidents/318',
      created_at: new Date(now - 47 * minute).toISOString(), assignments: [{ assignee: { summary: 'Priya Raman' } }],
    }] };
  }
  return undefined;
}

/** Answer one request. `files` are the service template's, `repositories` the names in the catalog. */
export function answer(request, { files, repositories, now = Date.now() }) {
  const { pathname, searchParams } = new URL(request.url);
  const read = request.method === 'GET';
  const tool = pathname.match(/^\/(github|pagerduty)(\/.*)$/);
  const found = read && tool && (tool[1] === 'github'
    ? github(tool[2], searchParams, files, repositories, now) : pagerduty(tool[2], searchParams, now));
  return found ? Response.json(found) : Response.json({ message: read ? 'Not Found' : 'This stand-in only answers reads' }, { status: read ? 404 : 403 });
}
