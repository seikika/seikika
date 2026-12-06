// Drive a connector process with the sandbox engine, the way `seikika serve` and
// `seikika connector test` drive one: the same rules, with the page's clock and transport.
//
// A transport starts one process: `spawn({ session, onLine, onExit })` returns
// `{ write(line), kill() }`. The browser uses a Web Worker per process (worker.mjs); the build
// script uses `node stdio.mjs` child processes.

/** Collects lines from a process and lets a caller wait for the next one. */
class Inbox {
  constructor() { this.lines = []; this.waiters = []; this.closed = null; }
  push(line) { const w = this.waiters.shift(); w ? w(line) : this.lines.push(line); }
  close(reason) { this.closed = reason; for (const w of this.waiters.splice(0)) w(null); }
  next(ms) {
    if (this.lines.length) return Promise.resolve(this.lines.shift());
    if (this.closed !== null) return Promise.resolve(null);
    return new Promise((resolve) => {
      const t = setTimeout(() => { this.waiters = this.waiters.filter((w) => w !== done); resolve(null); }, ms);
      const done = (line) => { clearTimeout(t); resolve(line); };
      this.waiters.push(done);
    });
  }
}

/**
 * Run the conformance kit against one process, as `seikika connector test` does.
 * `onExchange(label, sent, received)` reports progress. Aborting `signal` kills the process and
 * rejects. Returns the kit's checks.
 */
export async function conformance(engine, { spawn, records, timeoutMs = 30_000, onExchange = () => {}, signal }) {
  signal?.throwIfAborted();
  const { kit } = engine.call('kit.new', { records });
  const inbox = new Inbox();
  const proc = spawn({ session: 0, onLine: (l) => inbox.push(l), onExit: (r) => inbox.close(r ?? 'exited') });
  const abort = () => { inbox.lines.length = 0; inbox.close('aborted'); proc.kill(); };
  signal?.addEventListener('abort', abort, { once: true });
  const read = async (ms) => {
    const line = await inbox.next(ms);
    if (line === null) return null;
    try { return JSON.parse(line); } catch {
      // The host stops reading a pipe that broke framing: whatever followed is never seen.
      inbox.lines.length = 0;
      inbox.close('stdout is not JSON');
      proc.kill();
      return null;
    }
  };
  try {
    engine.call('kit.register', { kit, first: await read(Math.min(timeoutMs, 30_000)) });
    for (let ex = engine.call('kit.next', { kit }); ex; ex = engine.call('kit.next', { kit })) {
      signal?.throwIfAborted();
      if (inbox.closed === null) for (const line of ex.lines) proc.write(line);
      const got = [];
      const end = Date.now() + Math.min(ex.timeout_ms, timeoutMs);
      for (;;) {
        const m = await read(Math.max(0, end - Date.now()));
        if (!m) break;
        got.push(m);
        if (m.type === 'complete' && m.command_id === ex.await_id) break;
      }
      signal?.throwIfAborted();
      onExchange(ex.label, ex.lines, got);
      engine.call('kit.reply', { kit, messages: got });
    }
    signal?.throwIfAborted();
    return engine.call('kit.results', { kit });
  } finally {
    signal?.removeEventListener('abort', abort);
    proc.kill();
    engine.call('drop', { kit });
  }
}

/** Waits up to this long keep real time at any time scale. */
const UNSCALED_MS = 100;

/**
 * How long a wait of `ms` lasts at time scale `scale`. Only waits over UNSCALED_MS change, and none
 * drops below it: shorter waits race process starts, pipes and the hub's 100 ms batching, which do
 * not scale. The sandbox runtime scales a card's waits the same way.
 */
export function scaledDelay(ms, scale) {
  return ms > UNSCALED_MS ? Math.max(UNSCALED_MS, ms * scale) : ms;
}

/** A clock in milliseconds that runs `1 / scale` times as fast as the wall clock from now on. */
function scaledClock(scale) {
  if (scale === 1) return () => Date.now();
  const t0 = Date.now();
  return () => t0 + Math.floor((Date.now() - t0) / scale);
}

/**
 * A live session: Seikika's hub, framing, validation and reconciliation in the engine, one
 * connector process at a time, restarted with backoff when a session ends.
 */
export class Live {
  /**
   * @param engine   from engine.mjs
   * @param o.spawn  the transport
   * @param o.connector, o.records  the manifest's connector name and record kinds
   * @param o.onEvent(event)  each engine event, plus `start` and `line` events from the driver
   * @param o.timeScale  scales the driver's timers (the hub tick and restart backoff; see
   *   scaledDelay), and the engine's clock runs `1 / timeScale` as fast to match. The build check
   *   passes less than 1; the browser keeps 1, because readers watch the backoff.
   */
  constructor(engine, { spawn, connector, records, onEvent = () => {}, timeScale = 1, now = scaledClock(timeScale) }) {
    Object.assign(this, { engine, spawnProc: spawn, onEvent, now, timeScale });
    this.host = engine.call('host.new', { connector, records }).host;
    this.session = 0;
    this.proc = null;
    this.timers = new Set();
    this.flushTimer = null;
    this.stopped = false;
    this.ticker = setInterval(() => this.apply(this.call('host.tick')), scaledDelay(1000, timeScale));
  }

  call(op, args = {}) { return this.engine.call(op, { host: this.host, now: this.now(), ...args }); }

  later(ms, f) {
    const t = setTimeout(() => { this.timers.delete(t); if (!this.stopped) f(); }, scaledDelay(ms, this.timeScale));
    this.timers.add(t);
    return t;
  }

  /** Start the next connector process. */
  start() {
    if (this.stopped || this.proc) return;
    const session = this.session;
    const started = this.now();
    let open = true;
    const proc = {};
    const handle = this.spawnProc({
      session,
      onLine: (line) => { if (open && this.proc === proc) this.frame(line); },
      onExit: (reason) => { if (open && this.proc === proc) this.lost(reason || 'the process exited', started); },
    });
    Object.assign(proc, handle, { close: () => { open = false; handle.kill(); } });
    proc.started = started;
    this.proc = proc;
    this.onEvent({ kind: 'start', text: `process ${session + 1} started`, session });
  }

  frame(line) {
    this.onEvent({ kind: 'line', text: line.length > 400 ? `${line.slice(0, 400)}… (${line.length} bytes)` : line });
    this.apply(this.call('host.frame', { text: line }));
  }

  apply(step) {
    if (!step) return;
    for (const e of step.events) this.onEvent(e);
    for (const m of step.deliver) {
      this.onEvent({ kind: 'deliver', text: JSON.stringify(m), message: m });
      this.proc?.write(JSON.stringify(m));
    }
    if (this.flushTimer) { clearTimeout(this.flushTimer); this.timers.delete(this.flushTimer); this.flushTimer = null; }
    if (step.pending) this.flushTimer = this.later(step.idle_ms, () => { this.flushTimer = null; this.apply(this.call('host.flush')); });
    if (step.fatal && this.proc) this.lost(step.fatal, this.proc.started);
  }

  lost(reason, started) {
    const proc = this.proc;
    if (!proc) return;
    this.proc = null;
    proc.close();
    // The old process's partial batch was flushed by host.disconnect; its timer must not flush the next one's.
    if (this.flushTimer) { clearTimeout(this.flushTimer); this.timers.delete(this.flushTimer); this.flushTimer = null; }
    this.onEvent({ kind: 'stopped', text: `process ${this.session + 1} stopped: ${reason}` });
    const random = Math.floor(Math.random() * 2 ** 31);
    const { wait, events } = this.call('host.disconnect', { session_ms: this.now() - started, random });
    for (const e of events) this.onEvent(e);
    this.session += 1;
    this.onEvent({ kind: 'backoff', text: `restarting in ${(wait / 1000).toFixed(1)} s`, wait });
    this.later(wait, () => this.start());
  }

  /** Queue a command; returns its id. */
  enqueue(request) {
    const { id, step } = this.call('host.enqueue', { request });
    this.apply(step);
    return id;
  }

  state() { return this.call('host.state'); }

  /** Resolves once no command is queued or running, or after `ms` on the engine's clock. */
  async settle(ms = 30_000) {
    const end = this.now() + ms;
    while (this.now() < end) {
      const s = this.state();
      if (s.commands.every((c) => ['succeeded', 'partial', 'failed', 'cancelled', 'timed_out'].includes(c.status))) return s;
      await new Promise((r) => setTimeout(r, 50));
    }
    return this.state();
  }

  stop() {
    this.stopped = true;
    clearInterval(this.ticker);
    for (const t of this.timers) clearTimeout(t);
    this.timers.clear();
    if (this.proc) { this.proc.close(); this.proc = null; }
    this.engine.call('drop', { host: this.host });
  }
}
