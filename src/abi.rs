// SPDX-License-Identifier: MIT

//! Linear memory allocation helpers for the `devosd_alloc` / `devosd_free` contract (plugin
//! model v2; the calling convention shape is unchanged from v1).
//!
//! On `wasm32-unknown-unknown` buffers are real allocations in the plugin's linear memory and
//! pointers are WASM `i32` memory offsets. On native builds (unit tests, host-side tests) a
//! handle table stands in for linear memory so the same ABI glue can be exercised without
//! truncating 64-bit pointers to `i32`.

/// Allocates a buffer of `len` bytes in plugin memory and returns its pointer, or `0` on failure.
///
/// Buffers are freed with [`free`] using the same `len`, matching `devosd_alloc`/`devosd_free`.
///
/// # Safety
/// Callers must treat the returned region as uninitialized for `len` bytes and free it once.
pub unsafe fn alloc(len: i32) -> i32 {
    if len <= 0 {
        return 0;
    }
    unsafe { imp::alloc_bytes(len as usize) }
}

/// Frees a buffer previously returned by [`alloc`] or `devosd_fetch`.
///
/// `ptr == 0` or `len <= 0` is a no-op.
///
/// # Safety
/// `ptr` must have been returned by [`alloc`] with the same `len` and not freed yet.
pub unsafe fn free(ptr: i32, len: i32) {
    if ptr == 0 || len <= 0 {
        return;
    }
    unsafe { imp::free_bytes(ptr, len as usize) }
}

/// Allocates a plugin output buffer: `[u32 LE length][payload bytes]`.
///
/// Returns the pointer to the length prefix, or `0` on allocation failure.
///
/// # Safety
/// The returned buffer must be freed with [`free`] using `4 + payload.len()`.
pub unsafe fn alloc_output(payload: &[u8]) -> i32 {
    if payload.len() > crate::MAX_OUTPUT_BYTES {
        return 0;
    }
    let total = 4 + payload.len();
    let Ok(total_i32) = i32::try_from(total) else {
        return 0;
    };
    let ptr = unsafe { alloc(total_i32) };
    if ptr == 0 {
        return 0;
    }
    let len_bytes = (payload.len() as u32).to_le_bytes();
    let ok = unsafe { write_buffer(ptr, 0, &len_bytes) }
        && unsafe { write_buffer(ptr, 4, payload) };
    if !ok {
        unsafe { free(ptr, total_i32) };
        return 0;
    }
    ptr
}

/// Writes bytes into a buffer previously returned by [`alloc`].
///
/// Returns `false` if the buffer is invalid or the write is out of bounds.
///
/// # Safety
/// `ptr` must be a live pointer returned by [`alloc`].
pub unsafe fn write_buffer(ptr: i32, offset: usize, bytes: &[u8]) -> bool {
    if ptr == 0 {
        return false;
    }
    unsafe { imp::write_bytes(ptr, offset, bytes) }
}

/// Copies bytes out of a buffer previously returned by [`alloc`].
///
/// # Safety
/// `ptr` must be a live pointer returned by [`alloc`].
pub unsafe fn read_buffer(ptr: i32, offset: usize, len: usize) -> Option<Vec<u8>> {
    if ptr == 0 {
        return None;
    }
    unsafe { imp::read_bytes(ptr, offset, len) }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use std::alloc::{Layout, alloc as std_alloc, dealloc as std_dealloc};
    use std::ptr;

    pub unsafe fn alloc_bytes(len: usize) -> i32 {
        let Ok(layout) = Layout::from_size_align(len, 1) else {
            return 0;
        };
        let ptr = unsafe { std_alloc(layout) };
        if ptr.is_null() {
            0
        } else {
            ptr as usize as i32
        }
    }

    pub unsafe fn free_bytes(ptr: i32, len: usize) {
        let Ok(layout) = Layout::from_size_align(len, 1) else {
            return;
        };
        unsafe { std_dealloc(ptr as usize as *mut u8, layout) };
    }

    pub unsafe fn write_bytes(ptr: i32, offset: usize, bytes: &[u8]) -> bool {
        unsafe {
            ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                (ptr as usize as *mut u8).add(offset),
                bytes.len(),
            );
        }
        true
    }

    pub unsafe fn read_bytes(ptr: i32, offset: usize, len: usize) -> Option<Vec<u8>> {
        Some(unsafe {
            std::slice::from_raw_parts((ptr as usize as *const u8).add(offset), len).to_vec()
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::{Mutex, OnceLock};

    struct NativeBuffer {
        len: usize,
        data: Vec<u8>,
    }

    fn registry() -> &'static Mutex<HashMap<i32, NativeBuffer>> {
        static REGISTRY: OnceLock<Mutex<HashMap<i32, NativeBuffer>>> = OnceLock::new();
        REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn next_handle() -> i32 {
        static NEXT: AtomicI32 = AtomicI32::new(1);
        let handle = NEXT.fetch_add(1, Ordering::Relaxed);
        if handle <= 0 {
            // Overflow guard (never reached in practice).
            NEXT.store(2, Ordering::Relaxed);
            1
        } else {
            handle
        }
    }

    pub unsafe fn alloc_bytes(len: usize) -> i32 {
        let handle = next_handle();
        let mut data = Vec::new();
        if data.try_reserve_exact(len).is_err() {
            return 0;
        }
        data.resize(len, 0);
        registry()
            .lock()
            .expect("native buffer registry poisoned")
            .insert(handle, NativeBuffer { len, data });
        handle
    }

    pub unsafe fn free_bytes(ptr: i32, _len: usize) {
        registry()
            .lock()
            .expect("native buffer registry poisoned")
            .remove(&ptr);
    }

    pub unsafe fn write_bytes(ptr: i32, offset: usize, bytes: &[u8]) -> bool {
        let mut registry = registry()
            .lock()
            .expect("native buffer registry poisoned");
        let Some(buffer) = registry.get_mut(&ptr) else {
            return false;
        };
        if offset.checked_add(bytes.len()).is_none_or(|end| end > buffer.len) {
            return false;
        }
        buffer.data[offset..offset + bytes.len()].copy_from_slice(bytes);
        true
    }

    pub unsafe fn read_bytes(ptr: i32, offset: usize, len: usize) -> Option<Vec<u8>> {
        let registry = registry()
            .lock()
            .expect("native buffer registry poisoned");
        let buffer = registry.get(&ptr)?;
        let end = offset.checked_add(len)?;
        if end > buffer.len {
            return None;
        }
        Some(buffer.data[offset..end].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloc_free_and_output_layout() {
        let ptr = unsafe { alloc(8) };
        assert_ne!(ptr, 0);
        assert!(unsafe { write_buffer(ptr, 0, b"hello") });
        assert_eq!(
            unsafe { read_buffer(ptr, 0, 5) }.unwrap(),
            b"hello".to_vec()
        );
        unsafe { free(ptr, 8) };
        assert!(unsafe { read_buffer(ptr, 0, 5) }.is_none());
        assert_eq!(unsafe { alloc(0) }, 0);
        assert_eq!(unsafe { alloc(-5) }, 0);
        unsafe { free(0, 10) };

        let payload = br#"{"view":{"items":[]}}"#;
        let out = unsafe { alloc_output(payload) };
        assert_ne!(out, 0);
        let len_bytes = unsafe { read_buffer(out, 0, 4) }.unwrap();
        let len = u32::from_le_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]]) as usize;
        assert_eq!(len, payload.len());
        let data = unsafe { read_buffer(out, 4, len) }.unwrap();
        assert_eq!(data, payload.to_vec());
        unsafe { free(out, (4 + payload.len()) as i32) };
    }
}
