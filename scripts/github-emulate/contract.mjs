// Checks the connector's requests against GitHub's published description of its REST API
// (github-openapi.json), and answers with the examples GitHub publishes in it.
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import Ajv from 'ajv/dist/2019.js';

const api = JSON.parse(await readFile(new URL('github-openapi.json', import.meta.url), 'utf8'));
/** Works on GitHub.com, whose pagination links use it, but the description leaves it out. */
export const UNDOCUMENTED = /^\/repositories\/\d+$/;

/** An OpenAPI 3.0 schema as JSON Schema. `closed` refuses properties the description lacks. */
function schema(node, closed) {
  if (Array.isArray(node)) return node.map((item) => schema(item, closed));
  if (node === null || typeof node !== 'object') return node;
  if (node.$ref) return schema(resolve(node), closed);
  const { nullable, ...rest } = node;
  const out = Object.fromEntries(Object.entries(rest).map(([key, value]) => [key, key === 'properties'
    ? Object.fromEntries(Object.entries(value).map(([name, inner]) => [name, schema(inner, closed)]))
    : schema(value, closed)]));
  if (closed && out.properties && out.additionalProperties === undefined) out.additionalProperties = false;
  return nullable ? { anyOf: [{ type: 'null' }, out] } : out;
}

function resolve(node) {
  return node?.$ref ? resolve(node.$ref.slice(2).split('/').reduce((at, key) => at[key], api)) : node;
}

const ajv = new Ajv({ strict: false, validateFormats: false, coerceTypes: false, allErrors: true });
const coercing = new Ajv({ strict: false, validateFormats: false, coerceTypes: true });
const operations = Object.entries(api.paths).flatMap(([path, methods]) => {
  const names = [];
  // `ref` and `path` can hold slashes.
  const pattern = path.replace(/[\\^$.*+?()[\]|]/g, '\\$&').replace(/\{(\w+)\}/g, (_, name) => {
    names.push(name);
    return ['ref', 'path'].includes(name) ? '(.+)' : '([^/]+)';
  });
  return Object.entries(methods).map(([method, operation]) => ({
    name: `${method.toUpperCase()} ${path}`, method: method.toUpperCase(), path, operation,
    pattern: new RegExp(`^${pattern}$`),
  }));
});

/** The documented operation of a request; the most literal path wins. */
function find(method, pathname) {
  return operations.filter((o) => o.method === method && o.pattern.test(pathname))
    .toSorted((a, b) => a.path.split('{').length - b.path.split('{').length)[0];
}

/** What GitHub's description says is wrong with a request. */
export function problems(method, url, headers, body) {
  const { pathname, searchParams } = new URL(url, 'http://github');
  const found = [];
  // https://docs.github.com/en/rest/using-the-rest-api/getting-started-with-the-rest-api
  if (!headers['user-agent']) found.push('no User-Agent');
  if (headers.accept !== 'application/vnd.github+json') found.push(`Accept is ${headers.accept}`);
  if (!/^\d{4}-\d\d-\d\d$/.test(headers['x-github-api-version'] ?? '')) found.push('no API version');
  if (method === 'GET' && UNDOCUMENTED.test(pathname)) return found;
  const operation = find(method, pathname)?.operation;
  if (!operation) return [...found, 'not a documented call'];
  const query = new Map((operation.parameters ?? []).map(resolve)
    .filter((p) => p.in === 'query').map((p) => [p.name, p]));
  for (const [name, value] of searchParams) {
    const parameter = query.get(name);
    if (!parameter) found.push(`unknown query parameter ${name}`);
    else if (!coercing.validate({ type: 'object', properties: { value: schema(parameter.schema) } }, { value })) {
      found.push(`${name}=${value}: ${coercing.errorsText()}`);
    }
  }
  const content = resolve(operation.requestBody)?.content?.['application/json'];
  if (body === undefined) {
    if (resolve(operation.requestBody)?.required) found.push('no body');
  } else if (!content) found.push('a body that GitHub does not document');
  else if (!ajv.validate(schema(content.schema, true), body)) {
    found.push(...ajv.errors.map((e) => `body${e.instancePath} ${e.message} ${JSON.stringify(e.params)}`));
  }
  return found.map((problem) => `${method} ${pathname}: ${problem}`);
}

/** GitHub's published example of a successful answer. */
export function example(method, pathname) {
  const operation = find(method, pathname)?.operation;
  const [status, response] = Object.entries(operation?.responses ?? {}).find(([code]) => code < 300) ?? [404];
  const examples = resolve(response)?.content?.['application/json']?.examples;
  return { status: Number(status), body: resolve(Object.values(examples ?? {})[0])?.value };
}

/** A server that checks each request, then lets `answer(method, path, body, headers)` reply. */
export async function serve(answer) {
  const wrong = [];
  const seen = new Set();
  const server = createServer(async (request, response) => {
    const chunks = Buffer.concat(await Array.fromAsync(request));
    const body = chunks.length ? JSON.parse(chunks) : undefined;
    wrong.push(...problems(request.method, request.url, request.headers, body));
    seen.add(find(request.method, new URL(request.url, 'http://github').pathname)?.name);
    try {
      const reply = await answer(request.method, request.url, body, request.headers);
      response.writeHead(reply.status, { 'content-type': 'application/json', ...reply.headers });
      response.end(reply.body === undefined ? undefined : JSON.stringify(reply.body));
    } catch (error) {
      wrong.push(`${request.method} ${request.url}: no answer: ${error}`);
      response.writeHead(502);
      response.end();
    }
  });
  await new Promise((ready) => server.listen(0, '127.0.0.1', ready));
  return {
    url: `http://127.0.0.1:${server.address().port}`, wrong, seen,
    async close() {
      server.closeAllConnections();
      await new Promise((closed) => server.close(closed));
    },
  };
}

/** Pass checked requests on to another GitHub. */
export const forward = (upstream) => async (method, url, body, headers) => {
  const response = await fetch(upstream + url, {
    method, headers: { authorization: headers.authorization ?? '', 'content-type': 'application/json' },
    body: body && JSON.stringify(body),
  });
  const text = await response.text();
  return { status: response.status, body: text ? JSON.parse(text) : undefined };
};
