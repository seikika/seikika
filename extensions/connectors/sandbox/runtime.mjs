// The connector runtime the sandbox cards run on: a small JavaScript SDK for protocol v1, with no
// I/O of its own. The browser runs it in a Web Worker (one Worker is one connector process); Node
// runs it over stdio through stdio.mjs, so `seikika connector test` checks the same cards.
//
// A card is a script that calls `connector({...})` once. It sees these names:
//   connector(spec)  register; spec has name, version, capabilities, resync(kind, out), refresh(kind, ids, out)
//                    and, for the actions `capabilities.actions` lists, preview(action, cmd, out) and
//                    run(action, cmd, out)
//   upstream         a fake vendor API: list(), get(id), with knobs latency, fail and empty
//   log(level, msg)  a log message (stdout carries only protocol messages)
//   crash(reason)    end the process, as a panic would
//   sleep(ms), rand()   timers, and a seeded random number in [0, 1)
//   SESSION          how many times this connector has been started before (0 on the first run)
//   SERVICES, BUNDLED_PEOPLE   the sample data upstream serves
//   fetch            the platform's fetch, or one that always rejects when started `offline`
//   HUB              what the portal's `welcome` said: HUB.features, HUB.state, HUB.has(feature)
//
// Handlers get `out`: record(kind, id, data, observedAt?), notFound(kind, id), delete(kind, id),
// snapshotComplete(kind), state(kind, cursor) (kind null: the connector-wide cursor),
// progress(done, total?, unit?), retryAfter(seconds) before throwing a temporary failure,
// error(code, message, id?), raw(message) to send a line as written, `command` and an AbortSignal
// `signal`. For `preview` and `run` it also has effect(e), warning(text), blocker(text), plan(value),
// output(name, value), tracks(kind, id) for a run that carries on, and external(id, url?) to say
// where. Features the portal did not list in `welcome` are skipped, so a card runs unchanged
// against a portal without them. A `preview` or `run` of an action the card does not list completes
// `failed` with code `invalid`.
//
// Like the Rust SDK, the runtime acknowledges a command on arrival, runs one at a time, completes
// a command whose deadline has passed without running it, and on `cancel` or at the deadline
// completes `cancelled` and drops whatever the handler sends afterwards. Deadlines are whole
// seconds on the wire, so like the SDK it stops at the end of the deadline's second.

/** The services the fake upstream serves. */
export const SERVICES = [
  ['payments-api', 'payments', 1], ['checkout-web', 'payments', 2], ['ledger', 'payments', 1],
  ['search', 'growth', 2], ['auth', 'platform', 1], ['notifications', 'platform', 3],
  ['billing', 'payments', 2], ['inventory', 'growth', 3],
].map(([name, owner, tier]) => ({ id: `service:${name}`, data: { name, owner: `group:${owner}`, tier } }));

/** A synthetic sample of people, for cards that read a public API when the network is closed. */
export const BUNDLED_PEOPLE = [
  ['Ada', 'Okafor', 'Engineering', 'Staff engineer'], ['Ben', 'Lindqvist', 'Engineering', 'SRE'],
  ['Chen', 'Wu', 'Product', 'Product manager'], ['Dana', 'Ruiz', 'Support', 'Support lead'],
  ['Eli', 'Novak', 'Engineering', 'Platform engineer'], ['Fay', 'Haddad', 'Finance', 'Analyst'],
].map(([firstName, lastName, department, title], i) => ({
  id: i + 1, firstName, lastName, email: `${firstName.toLowerCase()}@example.com`, company: { department, title },
}));

/**
 * Start one connector process.
 *
 * @param {object} o
 * @param {string} o.code      the card's source
 * @param {(line: string) => void} o.send   write one stdout line
 * @param {(reason: string) => void} o.exit  the process ended (crash)
 * @param {number} [o.session] restarts so far
 * @param {number} [o.seed]    seed for rand()
 * @param {number} [o.timeScale] multiplies the card's own waits (sleep and upstream latency) over
 *   100 ms, down to 100 ms; a build check passes less than 1 so a 9 s stall takes a fraction of
 *   that. Shorter waits, which race the portal's next message, and deadlines, which are wall-clock
 *   times, are not scaled. The browser keeps 1: readers watch the stalls.
 * @returns {{ deliver(line: string): void }} write one stdin line
 */
export function start({ code, send, exit, session = 0, seed = 1, offline = false, timeScale = 1 }) {
  let state = (Math.abs(Math.floor(seed)) % 2147483646) + 1;
  const rand = () => (state = (state * 16807) % 2147483647) / 2147483647;
  // The rule of scaledDelay in npm/site/src/lib/connectors/driver.mjs, restated because this file
  // runs in workers as text and imports nothing.
  const unscaledMs = 100;
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms > unscaledMs ? Math.max(unscaledMs, ms * timeScale) : ms));
  let dead = false;
  const emit = (m) => { if (!dead) send(typeof m === 'string' ? m : JSON.stringify(m)); };
  const log = (level, message) => emit({ type: 'log', level, message: String(message) });
  const crash = (reason) => {
    if (!dead) { dead = true; exit(String(reason)); }
    throw new Error(`crashed: ${reason}`);
  };
  const upstream = {
    latency: [5, 25], fail: 0, empty: false,
    async wait() {
      const l = this.latency;
      await sleep(typeof l === 'function' ? l() : l[0] + rand() * (l[1] - l[0]));
      if (rand() < this.fail) throw new Error('upstream 503 Service Unavailable');
    },
    async list() { await this.wait(); return this.empty ? [] : SERVICES.map((s) => ({ ...s, data: { ...s.data } })); },
    async get(id) { await this.wait(); const s = SERVICES.find((x) => x.id === id); return s ? { ...s, data: { ...s.data } } : null; },
  };

  const HUB = { features: [], state: null, has(f) { return this.features.includes(f); } };
  let spec = null;
  const queue = [];
  let running = null;
  function connector(s) {
    if (spec) throw new Error('connector() may be called once');
    spec = s;
    emit({ type: 'register', connector: s.name, version: s.version, instance: `${s.name}-${session}`, capabilities: s.capabilities });
  }

  const complete = (id, status, counts, errors, result) =>
    emit({ type: 'complete', command_id: id, status, ...(counts ? { counts } : {}), ...(errors?.length ? { errors } : {}), ...result });

  async function run(cmd) {
    const id = cmd.command_id;
    if (cmd.deadline && Date.parse(cmd.deadline) + 999 < Date.now()) {
      complete(id, 'cancelled', null, [{ code: 'deadline_exceeded', message: "the command's deadline passed before it started" }]);
      return;
    }
    const counts = { records: 0, not_found: 0 };
    const errors = [];
    // What an action command reports in its `complete`.
    const result = {};
    const push = (k, v) => { (result[k] ||= []).push(v); };
    const control = new AbortController();
    let open = true;
    let retry = null;
    const say = (m) => { if (open) emit(m); };
    const out = {
      command: cmd, signal: control.signal,
      record(kind, externalId, data, observedAt) {
        if (!open) return;
        counts.records++;
        say({ type: 'record', kind, externalId, data, observed_at: observedAt || new Date().toISOString(), command_id: id });
      },
      notFound(kind, externalId) { if (open) { counts.not_found++; say({ type: 'not_found', kind, externalId, command_id: id }); } },
      delete(kind, externalId) { say({ type: 'delete', kind, externalId, command_id: id }); },
      snapshotComplete(kind) { say({ type: 'snapshot_complete', kind, command_id: id }); },
      state(kind, cursor) {
        if (kind == null) { if (HUB.has('connector_state')) say({ type: 'state', cursor, command_id: id }); }
        else say({ type: 'state', kind, cursor, command_id: id });
      },
      progress(done, total, unit) {
        if (HUB.has('progress')) say({ type: 'progress', command_id: id, done, ...(total != null ? { total } : {}), ...(unit ? { unit } : {}) });
      },
      retryAfter(seconds) { retry = Math.max(0, Math.floor(seconds)); },
      error(code, message, externalId) { errors.push(externalId ? { code, message, externalId } : { code, message }); },
      raw(m) { say(m); },
      effect(e) { push('effects', e); },
      warning(text) { push('warnings', String(text)); },
      blocker(text) { push('blockers', String(text)); },
      plan(value) { result.plan = value; },
      output(name, value) { (result.outputs ||= {})[name] = value; },
      tracks(kind, externalId) { result.tracks = { kind, externalId }; },
      external(externalId, url) {
        if (HUB.has('actions')) say({ type: 'ack', command_id: id, external: { id: externalId, ...(url ? { url } : {}) } });
      },
    };
    let stop;
    const stopped = new Promise((r) => { stop = r; });
    // Timers hold at most 2^31 - 1 ms (about 24 days); a later deadline needs no timer.
    const left = cmd.deadline ? Date.parse(cmd.deadline) + 999 - Date.now() : Infinity;
    const timer = left < 2 ** 31 ? setTimeout(() => stop('deadline_exceeded'), Math.max(0, left)) : null;
    running = { id, stop };
    const acts = cmd.command === 'preview' || cmd.command === 'run';
    const work = (async () => {
      if (acts) {
        const declared = spec.capabilities?.actions?.[cmd.action];
        const handler = spec[cmd.command];
        if (!declared || !handler || (cmd.command === 'preview' && declared.preview !== true)) {
          const e = new Error(`no ${cmd.command} of action ${cmd.action} here`);
          e.code = 'invalid';
          throw e;
        }
        await handler(cmd.action, cmd, out);
      } else if (cmd.command === 'resync') { for (const k of cmd.kinds || []) await spec.resync(k, out); }
      else await spec.refresh(cmd.kind, cmd.external_ids || [], out);
    })();
    try {
      const why = await Promise.race([work.then(() => null), stopped]);
      if (why) {
        open = false;
        control.abort(why);
        work.catch(() => {});
        complete(id, 'cancelled', counts, [why === 'deadline_exceeded'
          ? { code: 'deadline_exceeded', message: 'the command passed its deadline' }
          : { code: 'cancelled', message: 'cancelled by Seikika' }]);
      } else {
        complete(id, errors.length ? 'partial' : 'succeeded', counts, errors, acts ? result : undefined);
      }
    } catch (e) {
      if (dead) return;
      const failure = { code: (e && e.code) || 'source', message: String((e && e.message) || e) };
      if (retry != null && HUB.has('retry')) Object.assign(failure, { retryable: true, retry_after: retry });
      complete(id, 'failed', counts, [...errors, failure]);
    } finally {
      open = false;
      if (timer) clearTimeout(timer);
      running = null;
    }
  }

  async function pump() {
    while (!running && queue.length && !dead) await run(queue.shift());
  }

  const cardFetch = offline ? () => Promise.reject(new Error('offline')) : globalThis.fetch;
  new Function('connector', 'upstream', 'log', 'crash', 'sleep', 'rand', 'SESSION', 'SERVICES', 'BUNDLED_PEOPLE', 'fetch', 'HUB', code)(
    connector, upstream, log, crash, sleep, rand, session, SERVICES, BUNDLED_PEOPLE, cardFetch, HUB);
  if (!spec) crash('the card never called connector()');

  return {
    deliver(line) {
      let c;
      try { c = JSON.parse(line); } catch { log('warn', `skipped a command line that is not JSON: ${String(line).slice(0, 80)}`); return; }
      if (c && c.type === 'welcome') {
        HUB.features = Array.isArray(c.features) ? c.features : [];
        HUB.state = c.state ?? null;
        return;
      }
      // Anything else that is not a command comes from a newer portal: skip it.
      if (!c || c.type !== 'command') return;
      if (c.command === 'cancel') {
        if (running && running.id === c.target) running.stop('cancelled');
        else {
          const i = queue.findIndex((q) => q.command_id === c.target);
          if (i >= 0) complete(queue.splice(i, 1)[0].command_id, 'cancelled');
        }
        return;
      }
      emit({ type: 'ack', command_id: c.command_id });
      queue.push(c);
      pump();
    },
  };
}
