// The connector sandbox engine: crates/seikika-connect-wasm, which is Seikika's connector rules
// (seikika-connect-core) compiled for the browser. One instance keeps state across calls, so
// sandbox hosts and conformance kits live between them; each answer is JSON.
//
// The site loads it with `load(url)`; the build script and tests pass the bytes to `instantiate`.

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
    const answer = JSON.parse(decoder.decode(new Uint8Array(memory.buffer, out, len)));
    seikika_free(out, len);
    if (answer && typeof answer === 'object' && !Array.isArray(answer) && typeof answer.error === 'string') {
      throw new Error(`engine ${op}: ${answer.error}`);
    }
    return answer;
  }
  return { call };
}

let shared;
/** Load the engine once per page from `url`. */
export function load(url) {
  shared ??= (async () => {
    const module = WebAssembly.compileStreaming
      ? await WebAssembly.compileStreaming(fetch(url))
      : await WebAssembly.compile(await (await fetch(url)).arrayBuffer());
    return instantiate(module);
  })();
  return shared;
}
