// The browser transport: each connector process is a Web Worker running the sandbox runtime
// (extensions/connectors/sandbox/runtime.mjs) and one card. A worker has no DOM and cannot touch
// the page's variables, but it shares the site's origin: storage, same-origin fetch and the
// network. Run only code you would paste into the console. Terminating it is the browser's kill -9.

/** A `spawn` for driver.mjs that starts `code` in a fresh worker per process. */
export function workerSpawn(runtime, code) {
  return ({ session, onLine, onExit }) => {
    const boot = `
${runtime}
;(() => {
  let proc;
  const exit = (reason) => { postMessage({ exit: String(reason) }); close(); };
  try {
    proc = start({ code: ${JSON.stringify(code)}, session: ${Number(session)}, seed: 1, send: (line) => postMessage(line), exit });
  } catch (e) {
    exit(e && e.message ? e.message : e);
    return;
  }
  onmessage = (e) => proc.deliver(e.data);
  self.addEventListener('unhandledrejection', (e) => { e.preventDefault(); });
})();`;
    const url = URL.createObjectURL(new Blob([boot], { type: 'text/javascript' }));
    const worker = new Worker(url);
    let ended = false;
    const end = (reason) => {
      if (ended) return;
      ended = true;
      worker.terminate();
      URL.revokeObjectURL(url);
      onExit(reason);
    };
    worker.onmessage = (e) => {
      if (typeof e.data === 'string') onLine(e.data);
      else end(e.data?.exit ?? 'exited');
    };
    worker.onerror = (e) => {
      e.preventDefault();
      end(`uncaught error: ${e.message}`);
    };
    return {
      write: (line) => { if (!ended) worker.postMessage(line); },
      kill: () => { if (!ended) { ended = true; worker.terminate(); URL.revokeObjectURL(url); } },
    };
  };
}
