//! Raw JSON WebAssembly ABI, shared in shape with the connector sandbox.

#[allow(unsafe_code)]
mod random {
    #[link(wasm_import_module = "env")]
    unsafe extern "C" {
        fn seikika_random(ptr: *mut u8, len: usize);
    }

    /// getrandom's custom backend.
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

/// Pack a leaked buffer as `(ptr << 32) | len`, exact because wasm32 pointers are 32 bits.
fn leak(bytes: Vec<u8>) -> u64 {
    let mut bytes = bytes.into_boxed_slice();
    let (ptr, len) = (bytes.as_mut_ptr() as usize as u64, bytes.len() as u64);
    std::mem::forget(bytes);
    (ptr << 32) | len
}

/// Allocate `len` bytes for the caller to write input into.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn seikika_alloc(len: usize) -> *mut u8 {
    let mut buf = vec![0u8; len].into_boxed_slice();
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Free bytes from `seikika_alloc` or a result of `seikika_call`.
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

/// Answer the JSON request at `ptr..ptr+len` (from `seikika_alloc`, freed here). Returns
/// `(result ptr << 32) | result len`; free the result with `seikika_free`.
///
/// # Safety
/// `ptr` and `len` must come from `seikika_alloc`.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seikika_call(ptr: *mut u8, len: usize) -> u64 {
    // SAFETY: the caller hands over a buffer from `seikika_alloc`; it is ours to read and free.
    let input = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    leak(super::call(&input))
}
