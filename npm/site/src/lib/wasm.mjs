// JSON over the docs engines’ WebAssembly ABI. Each instance owns its memory.

/** Instantiate the engine from a compiled module or its bytes. */
export async function instantiate(source) {
  let memory;
  const env = { seikika_random: (ptr, len) => crypto.getRandomValues(new Uint8Array(memory.buffer, ptr, len)) };
  const module = source instanceof WebAssembly.Module ? source : await WebAssembly.compile(source);
  const instance = await WebAssembly.instantiate(module, { env });
  memory = instance.exports.memory;
  const { seikika_alloc, seikika_free, seikika_call } = instance.exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  /** Run one operation; throws on an `error` answer. */
  function call(op, args = {}) {
    const input = encoder.encode(JSON.stringify({ op, ...args }));
    const ptr = seikika_alloc(input.length);
    new Uint8Array(memory.buffer, ptr, input.length).set(input);
    const packed = seikika_call(ptr, input.length);
    const out = Number(packed >> 32n);
    const len = Number(packed & 0xffffffffn);
    let answer;
    try {
      answer = JSON.parse(decoder.decode(new Uint8Array(memory.buffer, out, len)));
    } finally {
      seikika_free(out, len);
    }
    if (answer && typeof answer === 'object' && !Array.isArray(answer) && typeof answer.error === 'string') {
      throw new Error(`engine ${op}: ${answer.error}`);
    }
    return answer;
  }
  return { call };
}

/** Fetch an engine from a static site asset. */
export async function fetchEngine(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Could not load the WebAssembly engine (HTTP ${response.status}).`);
  const mime = response.headers.get('Content-Type')?.trim();
  if (WebAssembly.compileStreaming && mime === 'application/wasm') {
    return instantiate(await WebAssembly.compileStreaming(response));
  }
  return instantiate(await response.arrayBuffer());
}
