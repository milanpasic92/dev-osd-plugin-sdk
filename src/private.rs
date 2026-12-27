// SPDX-License-Identifier: MIT

//! Runtime glue used by the `#[devosd::plugin]` macro expansion.

use crate::{Context, Result, Section, MAX_INPUT_BYTES, MAX_OUTPUT_BYTES};

/// Runs one `devosd_fetch` cycle.
///
/// Reads the input JSON from plugin memory, builds a [`Context`], calls `fetch`, normalizes and
/// serializes the output [`Section`], and returns a pointer to an ABI v1 output buffer
/// (`[u32 LE length][JSON bytes]`) or `0` on failure.
///
/// `manifest_anchor` is the embedded manifest static; touching it keeps the manifest bytes in
/// the compiled WASM data segment where `cargo devosd build` can extract them.
pub fn run_fetch<F>(
    input_ptr: i32,
    input_len: i32,
    max_rows: usize,
    manifest_anchor: &'static [u8],
    fetch: F,
) -> i32
where
    F: FnOnce(&Context) -> Result<Section>,
{
    let _ = std::hint::black_box(manifest_anchor.as_ptr());

    let section = match read_input(input_ptr, input_len) {
        Ok(input) => match Context::from_input_json(&input) {
            Ok(ctx) => match fetch(&ctx) {
                Ok(section) => section,
                Err(error) => Section::from_error(error.to_string()),
            },
            Err(error) => Section::from_error(format!("invalid plugin input: {error}")),
        },
        Err(message) => Section::from_error(message),
    };

    let mut json = section.to_json(max_rows);
    if json.len() > MAX_OUTPUT_BYTES {
        json = r#"{"error":"plugin output exceeded the 64 KiB limit"}"#.to_string();
    }
    unsafe { crate::abi::alloc_output(json.as_bytes()) }
}

fn read_input(input_ptr: i32, input_len: i32) -> std::result::Result<String, String> {
    if input_ptr <= 0 || input_len <= 0 {
        return Err("missing plugin input buffer".to_string());
    }
    if input_len as usize > MAX_INPUT_BYTES {
        return Err("plugin input exceeded the 64 KiB limit".to_string());
    }
    let bytes = unsafe { crate::abi::read_buffer(input_ptr, 0, input_len as usize) }
        .ok_or_else(|| "invalid plugin input buffer".to_string())?;
    String::from_utf8(bytes).map_err(|_| "plugin input is not valid UTF-8".to_string())
}
