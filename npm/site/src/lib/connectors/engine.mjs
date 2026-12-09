// The connector sandbox engine: crates/seikika-connect-wasm, which is Seikika's connector rules
// (seikika-connect-core) compiled for the browser. One instance keeps state across calls, so
// sandbox hosts and conformance kits live between them; each answer is JSON.
//
// The site loads it with `load(url)`; the build script and tests pass the bytes to `instantiate`.

import { fetchEngine } from '../wasm.mjs';

export { instantiate } from '../wasm.mjs';

let shared;
/** Load the engine once per page from `url`. */
export function load(url) {
  shared ??= fetchEngine(url);
  return shared;
}
