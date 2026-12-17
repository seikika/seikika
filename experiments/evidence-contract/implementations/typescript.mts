// Draft 0 interoperability profile. The controller supplies the plan and policy.
import assert from "node:assert/strict";
import { createHash, createPrivateKey, createPublicKey, sign, verify } from "node:crypto";
import { createInterface } from "node:readline";

type Part = { producer: string; measurement: string; ids: string[] };
type Plan = { minor: number; scope: string[]; mode: string; parts: Part[] };
type Grant = { scope: string[]; producer: string; modes: string[]; key: string };
type Policy = { now: number; maxAge: number; minor: number; trust: Grant[] };
type Row = { id: string; at: number; value: number | null };
type Shard = { index: number; captured: number; rows: Row[]; extensions: Record<string, string> };
type Packet = { body: string; signature: string };
type Produce = Shard & { op: "produce"; plan: Plan; privateKey: string };
type Read = { op: "read"; plan: Plan; policy: Policy; packets: Packet[] };

const label = (s: unknown) => typeof s === "string" && /^[a-zA-Z0-9:_.-]{1,160}$/.test(s);
const unsigned = (n: number) => Number.isSafeInteger(n) && n >= 0;

// Stringifying a sorted object directly would reorder keys like "10" and "2".
function sorted(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(sorted).join(",")}]`;
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  const fields = value as Record<string, unknown>;
  return "{" + Object.keys(fields).sort().map(key =>
    JSON.stringify(key) + ":" + sorted(fields[key])
  ).join(",") + "}";
}

function encode(plan: Plan, intent: string, shard: Shard): string {
  const { index, captured, rows, extensions } = shard;
  const ordered = rows.map(({ id, at, value }) => ({ id, at, value }));
  return `{"version":[0,${plan.minor}],"requires":[],"intent":"${intent}",` +
    `"index":${index},"status":"complete","captured":${captured},` +
    `"rows":${JSON.stringify(ordered)},"extensions":${sorted(extensions)}}`;
}

function produce(request: Produce, intent: string) {
  const body = encode(request.plan, intent, request);
  const key = createPrivateKey({
    key: Buffer.from(request.privateKey, "base64"), format: "der", type: "pkcs8",
  });
  assert(key.asymmetricKeyType === "ed25519");
  const signature = sign(null, Buffer.from(body), key).toString("base64");
  return { ok: true, body, signature };
}

function authorized(packet: Packet, plan: Plan, producer: string, trust: Grant[]): boolean {
  assert(typeof packet.signature === "string" && packet.signature.length === 88);
  const sig = Buffer.from(packet.signature, "base64");
  assert(sig.length === 64 && sig.toString("base64") === packet.signature);
  return trust.some(grant => {
    if (grant.producer !== producer || !grant.modes.includes(plan.mode)) return false;
    if (JSON.stringify(grant.scope) !== JSON.stringify(plan.scope)) return false;
    const key = createPublicKey({
      key: Buffer.from(grant.key, "base64"), format: "der", type: "spki",
    });
    return key.asymmetricKeyType === "ed25519" && verify(null, Buffer.from(packet.body), key, sig);
  });
}

function checkShard(shard: Shard, plan: Plan, policy: Policy): Part {
  const { index, captured, rows, extensions } = shard;
  assert(unsigned(index) && index < plan.parts.length);
  const part = plan.parts[index];
  const earliest = policy.now - policy.maxAge;
  assert(unsigned(captured) && captured >= earliest && captured <= policy.now);
  assert(Array.isArray(rows) && rows.length === part.ids.length);
  const expected = new Set(part.ids);
  for (const { id, at, value } of rows) {
    assert(label(id) && expected.delete(id));
    assert(unsigned(at) && at >= earliest && at <= captured);
    assert(plan.mode === "delete" ? value === null : value !== null && unsigned(value) && value <= 100);
  }
  assert(extensions && typeof extensions === "object" && !Array.isArray(extensions));
  for (const [key, value] of Object.entries(extensions)) assert(label(key) && label(value));
  return part;
}

function read({ plan, policy, packets }: Read, intent: string) {
  assert(plan.minor <= policy.minor);
  assert(Array.isArray(packets) && packets.length === plan.parts.length);
  const bodies: string[] = [];
  const captures = new Map<string, number>();
  for (const packet of packets) {
    assert(Object.keys(packet).length === 2 && typeof packet.body === "string");
    assert(Buffer.byteLength(packet.body) <= 1048576);
    const shard: Shard = JSON.parse(packet.body);
    const { producer, measurement } = checkShard(shard, plan, policy);
    // Rebuilding from the trusted plan rejects duplicates, extra fields and alternate spellings.
    assert(packet.body === encode(plan, intent, shard));
    assert(authorized(packet, plan, producer, policy.trust));
    const pair = JSON.stringify([producer, measurement]);
    assert(!captures.has(pair) || captures.get(pair) === shard.captured);
    captures.set(pair, shard.captured);
    assert(bodies[shard.index] === undefined);
    bodies[shard.index] = packet.body;
  }
  return { ok: true, bodies };
}

function respond(line: string) {
  const request: Produce | Read = JSON.parse(line);
  assert([0, 1, 2].includes(request.plan.minor));
  const intent = createHash("sha256").update("seikika-trial\n").update(sorted(request.plan)).digest("hex");
  if (request.op === "produce") return produce(request, intent);
  assert(request.op === "read");
  assert.deepEqual(Object.keys(request).sort(), ["op", "packets", "plan", "policy"]);
  // The driver sends compact JSON.stringify output. Round-trip the envelope
  // to catch duplicate packet fields that JSON.parse silently discards.
  assert(JSON.stringify(request) === line);
  return read(request, intent);
}

for await (const line of createInterface({ input: process.stdin, crlfDelay: Infinity })) {
  try {
    console.log(JSON.stringify(respond(line)));
  } catch {
    console.log('{"ok":false}');
  }
}
