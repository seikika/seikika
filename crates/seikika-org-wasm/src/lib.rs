//! The federation playground's engine (docs/design/enterprise-federation.md §6): `seikika-org`
//! compiled to `wasm32-unknown-unknown`, with a five-function ABI and one import,
//! `env.seikika_random(ptr, len)`, which fills memory with random bytes (getrandom's `custom`
//! backend, selected for this target in `.cargo/config.toml`).
//!
//! ```js
//! let memory;
//! const env = { seikika_random: (p, n) => crypto.getRandomValues(new Uint8Array(memory.buffer, p, n)) };
//! const { instance } = await WebAssembly.instantiate(bytes, { env });
//! memory = instance.exports.memory;
//! const { seikika_alloc, seikika_free, seikika_evaluate } = instance.exports;
//! const input = new TextEncoder().encode(yaml);
//! const ptr = seikika_alloc(input.length);
//! new Uint8Array(memory.buffer, ptr, input.length).set(input);
//! const packed = seikika_evaluate(ptr, input.length);          // BigInt: (out ptr << 32) | out len
//! const out = Number(packed >> 32n), len = Number(packed & 0xffffffffn);
//! const json = new TextDecoder().decode(new Uint8Array(memory.buffer, out, len));
//! seikika_free(out, len);
//! ```
//!
//! `seikika_evaluate` frees its input. The result is the JSON `seikika_org::evaluate_text`
//! returns. `seikika_simulate` works the same way for the evolution simulator: its input is a
//! JSON request and its result the JSON `seikika_org::simulate_text` returns. A panic aborts the instance, so the page creates a new one for the next run.

/// Evaluate scenario YAML; the playground's whole API in safe Rust.
pub fn evaluate(text: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(text);
    serde_json::to_vec(&seikika_org::evaluate_text(&text)).unwrap_or_default()
}

/// Run an evolution simulator request (`seikika_org::simulate_text`).
pub fn simulate(text: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(text);
    serde_json::to_vec(&seikika_org::simulate_text(&text)).unwrap_or_default()
}

/// The crate's version, for the playground's footer.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
mod random {
    #[link(wasm_import_module = "env")]
    unsafe extern "C" {
        fn seikika_random(ptr: *mut u8, len: usize);
    }

    /// getrandom 0.3's custom backend.
    ///
    /// # Safety
    /// getrandom passes a writable buffer of `len` bytes.
    #[unsafe(no_mangle)]
    unsafe extern "Rust" fn __getrandom_v03_custom(
        dest: *mut u8,
        len: usize,
    ) -> Result<(), getrandom::Error> {
        // SAFETY: the host writes exactly `len` bytes at `dest`, which getrandom owns.
        unsafe { seikika_random(dest, len) };
        Ok(())
    }
}

/// Pack a leaked buffer as `(ptr << 32) | len`, exact because wasm32 pointers are 32 bits. The
/// exports below exist only on wasm32 for that reason.
#[cfg(target_arch = "wasm32")]
fn leak(bytes: Vec<u8>) -> u64 {
    let mut bytes = bytes.into_boxed_slice();
    let (ptr, len) = (bytes.as_mut_ptr() as usize as u64, bytes.len() as u64);
    std::mem::forget(bytes);
    (ptr << 32) | len
}

#[cfg(target_arch = "wasm32")]
/// Allocate `len` bytes for the caller to write input into.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn seikika_alloc(len: usize) -> *mut u8 {
    let mut buf = vec![0u8; len].into_boxed_slice();
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[cfg(target_arch = "wasm32")]
/// Free bytes from `seikika_alloc` or a result of `seikika_evaluate`.
///
/// # Safety
/// `ptr` and `len` must come from one of those calls, and be freed once.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seikika_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        // SAFETY: the caller passes back a boxed slice this module leaked, exactly once.
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
    }
}

#[cfg(target_arch = "wasm32")]
/// Evaluate the scenario YAML at `ptr..ptr+len` (from `seikika_alloc`, freed here). Returns
/// `(result ptr << 32) | result len`; free the result with `seikika_free`.
///
/// # Safety
/// `ptr` and `len` must come from `seikika_alloc`.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seikika_evaluate(ptr: *mut u8, len: usize) -> u64 {
    // SAFETY: the caller hands over a buffer from `seikika_alloc`; it is ours to read and free.
    let input = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    leak(evaluate(&input))
}

#[cfg(target_arch = "wasm32")]
/// Run the simulator request at `ptr..ptr+len` (JSON, from `seikika_alloc`, freed here).
/// Returns the answer packed like `seikika_evaluate`'s.
///
/// # Safety
/// `ptr` and `len` must come from `seikika_alloc`.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seikika_simulate(ptr: *mut u8, len: usize) -> u64 {
    // SAFETY: the caller hands over a buffer from `seikika_alloc`; it is ours to read and free.
    let input = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    leak(simulate(&input))
}

#[cfg(target_arch = "wasm32")]
/// The version string, packed like `seikika_evaluate`'s result.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn seikika_version() -> u64 {
    leak(version().as_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    #[test]
    fn simulates_and_reports_bad_requests() {
        let out: serde_json::Value = serde_json::from_slice(&super::simulate(b"{}")).unwrap();
        assert!(out["error"].as_str().unwrap().contains("scenario"));
    }

    #[test]
    fn evaluates_text_and_reports_bad_input() {
        let out: serde_json::Value =
            serde_json::from_slice(&super::evaluate(b"name: [unclosed")).unwrap();
        assert_eq!(out["ok"], false);
        assert!(
            out["scenarioErrors"][0]
                .as_str()
                .unwrap()
                .starts_with("scenario:")
        );
    }
}
