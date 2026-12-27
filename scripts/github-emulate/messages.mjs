// Checks what the connector writes against the connector protocol, as the server does.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import Ajv from 'ajv/dist/2020.js';

const schema = new URL('../../crates/seikika-model/schema/connector-messages.schema.json', import.meta.url);
const ajv = new Ajv({ strict: false, validateFormats: false });
const protocol = JSON.parse(await readFile(schema, 'utf8'));
ajv.addSchema(protocol);
const definitions = { not_found: 'notFound', snapshot_complete: 'snapshotComplete' };

/** The messages in a connector's output, one for each line. */
export function parseMessages(stdout) {
  const messages = stdout.trim().split('\n').map((line) => JSON.parse(line));
  for (const message of messages) {
    // One kind of message, so that a mistake is not reported once for each of the others.
    const valid = ajv.getSchema(`${protocol.$id}#/$defs/${definitions[message.type] ?? message.type}`);
    assert.ok(valid?.(message), `${JSON.stringify(message)}: ${ajv.errorsText(valid?.errors)}`);
  }
  return messages;
}
