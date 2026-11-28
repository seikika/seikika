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
      if (message?.type === 'command' && typeof message.command_id === 'string' && message.command_id) {
        yield message;
      }
    }
  }
  if (length) throw new Error('unterminated input frame');
}

export async function serve({ name, version, kind, scan, lookup }) {
  if (!/^[a-z0-9-]+$/.test(kind)) throw new Error('invalid record kind');
  await write({ type: 'register', connector: name, version, instance: name + '-' + process.pid,
    capabilities: { resync: [kind], refresh: { [kind]: ['external_ids'] }, max_concurrency: 1 } });
  for await (const command of commands()) {
    if (command.command === 'cancel') continue;
    const reply = message => write({ ...message, command_id: command.command_id });
    await reply({ type: 'ack' });
    const counts = { records: 0, not_found: 0 };
    let result;
    try {
      const deadline = Object.hasOwn(command, 'deadline') ? Date.parse(command.deadline) : Infinity;
      if (Number.isNaN(deadline)) throw new ConnectorError('invalid_command', 'invalid deadline');
      const checkDeadline = () => {
        if (Date.now() >= deadline) throw new ConnectorError('deadline', 'command deadline elapsed');
      };
      checkDeadline();
      const record = async (externalId, data) => {
        checkDeadline();
        if (typeof externalId !== 'string' || !/^[a-z0-9-]+:.+$/s.test(externalId)
            || !data || typeof data !== 'object' || Array.isArray(data)) {
          throw new ConnectorError('source', 'invalid source record');
        }
        await reply({ type: 'record', kind, externalId, data });
        counts.records++;
      };
      if (command.command === 'resync' && Array.isArray(command.kinds)
          && command.kinds.length === 1 && command.kinds[0] === kind) {
        for await (const [id, data] of scan()) await record(id, data);
        checkDeadline();
        await reply({ type: 'snapshot_complete', kind });
      } else if (command.command === 'refresh' && command.kind === kind) {
        if ('selector' in command || 'since' in command) throw new ConnectorError('unsupported', 'unsupported refresh scope');
        if (!Array.isArray(command.external_ids) || command.external_ids.some(id => typeof id !== 'string')) {
          throw new ConnectorError('invalid_command', 'expected external_ids array of strings');
        }
        for (const externalId of new Set(command.external_ids)) {
          checkDeadline();
          const data = await lookup(externalId);
          checkDeadline();
          if (data === null) {
            await reply({ type: 'not_found', kind, externalId });
            counts.not_found++;
          } else {
            await record(externalId, data);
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
