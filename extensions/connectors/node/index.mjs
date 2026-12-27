import { stdin, stdout } from 'node:process';

const maxFrame = 8 * 1024 * 1024;
// The enclosing record uses one of the Rust JSON reader's 127 container levels.
const maxDataDepth = 126;
const utf8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

export class ConnectorError extends Error {
  /**
   * @param {string} code
   * @param {string} message
   * @param {NonNullable<ConstructorParameters<typeof import('./index.mjs').ConnectorError>[2]>} [options]
   */
  constructor(code, message, { retryAfter } = {}) {
    if (typeof code !== 'string' || !code.isWellFormed() ||
        typeof message !== 'string' || !message.isWellFormed()) {
      throw new TypeError('expected a string error code and message');
    }
    if (retryAfter !== undefined && !(Number.isInteger(retryAfter) && retryAfter >= 0 && retryAfter <= 86400)) {
      throw new RangeError('retryAfter must be a whole number of seconds from 0 to 86400');
    }
    super(message);
    this.name = 'ConnectorError';
    this.code = code;
    this.retryAfter = retryAfter;
  }
}

class DeadlinePassed extends ConnectorError {
  constructor() {
    super('deadline_exceeded', 'command deadline elapsed');
  }
}

export const deleted = Symbol('deleted');

function isObject(value) {
  if (value === null || typeof value !== 'object') return false;
  const prototype = Object.getPrototypeOf(value);
  return prototype === null || prototype === Object.prototype;
}

export function readConfig() {
  try {
    const config = JSON.parse(process.env.SEIKIKA_CONNECTOR_CONFIG ?? '{}');
    if (isObject(config)) return strictJson(config);
  } catch {
    // JSON.parse diagnostics can quote the configuration, including credentials.
  }
  throw new ConnectorError('configuration', 'SEIKIKA_CONNECTOR_CONFIG must be a JSON object');
}

// Copy only representable data. JSON.stringify otherwise drops undefined properties,
// replaces array holes and non-finite numbers with null, and lets toJSON change the shape.
function strictJson(value, maxDepth = Infinity, ancestors = new Set()) {
  if (value === null || typeof value === 'boolean' || Number.isFinite(value) ||
      (typeof value === 'string' && value.isWellFormed())) return value;
  if (!Array.isArray(value) && !isObject(value)) throw new Error('invalid JSON value');
  if (ancestors.has(value)) throw new Error('cyclic JSON value');
  if (ancestors.size === maxDepth) throw new ConnectorError('limit', 'record data exceeds 126 nested containers');
  ancestors.add(value);
  const copyField = field => strictJson(field, maxDepth, ancestors);
  const result = Array.isArray(value) ? Array.from(value, copyField)
    : Object.fromEntries(Object.entries(value).map(([key, field]) => {
      if (!key.isWellFormed()) throw new Error('invalid JSON key');
      return [key, copyField(field)];
    }));
  ancestors.delete(value);
  return result;
}

async function write(message) {
  const line = JSON.stringify(message);
  if (Buffer.byteLength(line) > maxFrame) throw new ConnectorError('limit', 'output frame exceeds 8 MiB');
  await new Promise((resolve, reject) => {
    stdout.write(line + '\n', error => error ? reject(error) : resolve());
  });
}

async function* commands() {
  let parts = [], length = 0;
  for await (const chunk of stdin) {
    let offset = 0;
    while (offset < chunk.length) {
      const newline = chunk.indexOf(10, offset);
      const end = newline < 0 ? chunk.length : newline;
      length += end - offset;
      if (length > maxFrame) throw new Error('input frame exceeds 8 MiB');
      parts.push(chunk.subarray(offset, end));
      offset = end + 1;
      if (newline < 0) continue;
      let message;
      try {
        message = JSON.parse(utf8.decode(Buffer.concat(parts, length)));
      } catch {
        console.error('invalid JSON frame');
      }
      parts = [];
      length = 0;
      if (message?.type === 'welcome' && message.protocol === 'v1' &&
          Array.isArray(message.features) && message.features.every(feature => typeof feature === 'string')) {
        yield message;
        continue;
      }
      const id = message?.command_id;
      const legacy = message?.command === 'resync' && (id === 'report' || id === 'drive_resync');
      if (message?.type === 'command' && typeof id === 'string' && (/^cmd_[A-Za-z0-9]+$/.test(id) || legacy)) {
        yield message;
      }
    }
  }
  if (length) throw new Error('unterminated input frame');
}

function parseDeadline(value) {
  const error = () => new ConnectorError('invalid_command', 'invalid deadline');
  if (typeof value !== 'string' || value.startsWith('0000-') ||
      !/^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]+)?(?:Z|[+-](?:[01][0-9]|2[0-3]):[0-5][0-9])$/.test(value)) {
    throw error();
  }
  // Date.parse normalizes dates such as February 31. Check the civil fields
  // independently of the offset before using the instant.
  const civil = value.slice(0, 19);
  const utc = Date.parse(civil + 'Z');
  const instant = Date.parse(value);
  if (!Number.isFinite(utc) || !Number.isFinite(instant) || new Date(utc).toISOString().slice(0, 19) !== civil) {
    throw error();
  }
  return instant;
}

// The message of an unexpected error can hold a token or a private answer, so the log gets only its
// name and the code that threw it.
function whereItFailed(cause) {
  if (!(cause instanceof Error)) return 'a thrown ' + typeof cause;
  const frames = String(cause.stack).split('\n').flatMap(line => /^ {4}at .*?([^/\\(]+:\d+:\d+)\)?$/.exec(line)?.[1] ?? []);
  return [cause.constructor.name, ...frames.slice(0, 3)].join(' at ') + '. Throw a ConnectorError to say why';
}

export async function serve({ name, version, kinds }) {
  if ((process.env.SEIKIKA_CONNECTOR_PROTOCOL ?? 'v1') !== 'v1') {
    throw new Error('unsupported Seikika connector protocol');
  }
  if (typeof name !== 'string' || !name.trim() || !name.isWellFormed() ||
      typeof version !== 'string' || !version.trim() || !version.isWellFormed()) {
    throw new TypeError('expected a connector name and version');
  }
  if (!isObject(kinds)) throw new TypeError('expected a map of record kinds');
  const sources = new Map(Object.entries(kinds));
  const resync = [...sources.keys()].sort();
  if (!resync.length || resync.some(k => !/^[a-z0-9-]+$/.test(k))) throw new Error('expected named record kinds');
  for (const source of sources.values()) {
    if (typeof source?.scan !== 'function' ||
        (source.lookup !== undefined && typeof source.lookup !== 'function')) {
      throw new TypeError('expected a scan function and an optional lookup function');
    }
  }
  const refresh = Object.fromEntries(resync.filter(k => sources.get(k).lookup).map(k => [k, ['external_ids']]));
  await write({ type: 'register', connector: name, version, instance: name + '-' + process.pid,
    capabilities: { resync, refresh, max_concurrency: 1 } });
  let retry = false;
  for await (const command of commands()) {
    if (command.type === 'welcome') {
      retry = command.features.includes('retry');
      continue;
    }
    if (command.command === 'cancel') continue;
    const reply = message => write({ ...message, command_id: command.command_id });
    await reply({ type: 'ack' });
    const counts = { records: 0, not_found: 0 };
    let result;
    try {
      if (command.command === 'refresh' && (!Object.hasOwn(command, 'deadline') ||
          !['interactive', 'verification', 'freshness', 'background'].includes(command.priority))) {
        throw new ConnectorError('invalid_command', 'refresh requires priority and deadline');
      }
      const deadline = Object.hasOwn(command, 'deadline') ? parseDeadline(command.deadline) : Infinity;
      const checkDeadline = () => {
        if (Date.now() >= deadline) throw new DeadlinePassed();
      };
      checkDeadline();
      const record = async (kind, externalId, data) => {
        checkDeadline();
        if (typeof externalId !== 'string' || !/^[a-z0-9-]+:.+$/.test(externalId)
            || !externalId.isWellFormed() || !(isObject(data) || data === deleted)) {
          throw new ConnectorError('source', 'invalid source record');
        }
        if (data === deleted) {
          await reply({ type: 'delete', kind, externalId });
          counts.deletes = (counts.deletes ?? 0) + 1;
          return;
        }
        await reply({ type: 'record', kind, externalId, data: strictJson(data, maxDataDepth) });
        counts.records++;
      };
      if (command.command === 'resync') {
        if (!Array.isArray(command.kinds) || command.kinds.some(k => typeof k !== 'string')) {
          throw new ConnectorError('invalid_command', 'expected kinds array of strings');
        }
        if (command.kinds.some(k => !sources.has(k))) throw new ConnectorError('unsupported', 'unsupported command or kind');
        for (const kind of new Set(command.kinds)) {
          checkDeadline();
          for await (const [id, data] of sources.get(kind).scan()) await record(kind, id, data);
          checkDeadline();
          await reply({ type: 'snapshot_complete', kind });
        }
      } else if (command.command === 'refresh') {
        const kind = command.kind;
        const source = sources.get(kind);
        if (!source?.lookup) throw new ConnectorError('unsupported', 'unsupported command or kind');
        if ('selector' in command || 'since' in command) throw new ConnectorError('unsupported', 'unsupported refresh scope');
        if (!Array.isArray(command.external_ids) || command.external_ids.some(id => typeof id !== 'string' || !id.isWellFormed())) {
          throw new ConnectorError('invalid_command', 'expected external_ids array of strings');
        }
        for (const externalId of new Set(command.external_ids)) {
          checkDeadline();
          const data = await source.lookup(externalId);
          checkDeadline();
          if (data === null) {
            await reply({ type: 'not_found', kind, externalId });
            counts.not_found++;
          } else {
            await record(kind, externalId, data);
          }
        }
      } else {
        throw new ConnectorError('unsupported', 'unsupported command or kind');
      }
      result = { status: 'succeeded' };
    } catch (cause) {
      if (!(cause instanceof ConnectorError)) console.error('source failed: ' + whereItFailed(cause));
      const error = cause instanceof ConnectorError ? cause : new ConnectorError('source', 'source failed');
      const detail = { code: error.code, message: error.message };
      if (retry && error.retryAfter !== undefined) {
        detail.retryable = true;
        detail.retry_after = error.retryAfter;
      }
      result = { status: cause instanceof DeadlinePassed ? 'cancelled' : 'failed', errors: [detail] };
    }
    try {
      await reply({ type: 'complete', ...result, counts });
    } catch (error) {
      if (!(error instanceof ConnectorError) || error.code !== 'limit') throw error;
      await reply({ type: 'complete', status: 'failed', counts, errors: [{ code: error.code, message: error.message }] });
    }
  }
}
