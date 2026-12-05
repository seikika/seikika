import { stdin, stdout } from 'node:process';

const maxFrame = 8 * 1024 * 1024;
const utf8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

export class ConnectorError extends Error {
  constructor(code, message) {
    super(message);
    this.code = code;
  }
}

async function write(message) {
  const line = JSON.stringify(message, (_, value) => {
    if (typeof value === 'number' && !Number.isFinite(value)) throw new Error('invalid number');
    return value;
  });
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

export async function serve({ name, version, kinds }) {
  if ((process.env.SEIKIKA_CONNECTOR_PROTOCOL ?? 'v1') !== 'v1') {
    throw new Error('unsupported Seikika connector protocol');
  }
  const sources = new Map(Object.entries(kinds));
  const resync = [...sources.keys()].sort();
  if (!resync.length || resync.some(k => !/^[a-z0-9-]+$/.test(k))) throw new Error('expected named record kinds');
  const refresh = Object.fromEntries(resync.filter(k => sources.get(k).lookup).map(k => [k, ['external_ids']]));
  await write({ type: 'register', protocol: 'v1', connector: name, version, instance: name + '-' + process.pid,
    capabilities: { resync, refresh, max_concurrency: 1 } });
  for await (const command of commands()) {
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
        if (Date.now() >= deadline) throw new ConnectorError('deadline', 'command deadline elapsed');
      };
      checkDeadline();
      const record = async (kind, externalId, data) => {
        checkDeadline();
        if (typeof externalId !== 'string' || !/^[a-z0-9-]+:.+$/.test(externalId)
            || !data || typeof data !== 'object' || Array.isArray(data)) {
          throw new ConnectorError('source', 'invalid source record');
        }
        await reply({ type: 'record', kind, externalId, data });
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
        if (!Array.isArray(command.external_ids) || command.external_ids.some(id => typeof id !== 'string')) {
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
      const { code, message } = cause instanceof ConnectorError ? cause : new ConnectorError('source', 'source failed');
      result = { status: 'failed', errors: [{ code, message }] };
    }
    await reply({ type: 'complete', ...result, counts });
  }
}
