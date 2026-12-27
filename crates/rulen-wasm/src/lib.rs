//! Zero-dependency WebAssembly & C-ABI binding for `rulen`.
//! Build for browser/edge runtimes via:
//! `cargo build -p rulen-wasm --target wasm32-unknown-unknown --profile release-lite`

use std::cell::RefCell;

use rulen_layout::{evaluate_scene, layout, layout_autofix};
use rulen_mcp::eval_to_json;
use rulen_parse::parse;
use rulen_render::render_svg;
use rulen_theme::Theme;

thread_local! {
    static RESULT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Safe high-level Rust API mirroring the WASM exports.
pub fn render_svg_from_source(source: &str, theme_name: &str, autofix: bool, sketch: bool) -> Result<String, String> {
    let mut diag = parse(source).map_err(|e| e.to_string())?;
    if sketch {
        diag.sketch = true;
    }
    let scene = if autofix {
        layout_autofix(&diag, 12).0
    } else {
        layout(&diag, 0)
    };
    let theme = Theme::by_name(if theme_name.is_empty() {
        diag.theme.as_deref().unwrap_or("linear-dark")
    } else {
        theme_name
    });
    Ok(render_svg(&scene, &theme))
}

pub fn eval_json_from_source(source: &str, autofix: bool) -> Result<String, String> {
    let diag = parse(source).map_err(|e| e.to_string())?;
    if autofix {
        let (_, best, base) = layout_autofix(&diag, 12);
        Ok(format!(
            r#"{{"baseline":{},"optimized":{}}}"#,
            eval_to_json(&base),
            eval_to_json(&best)
        ))
    } else {
        let scene = layout(&diag, 0);
        Ok(eval_to_json(&evaluate_scene(&scene)))
    }
}

/// Allocate `len` bytes in WASM linear memory for host-to-guest UTF-8 input transfer.
#[unsafe(no_mangle)]
pub extern "C" fn rulen_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Free a buffer previously allocated by `rulen_alloc`.
///
/// # Safety
/// `ptr` and `len` must match a prior `rulen_alloc(len)` call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rulen_dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        let _ = unsafe { Vec::from_raw_parts(ptr, 0, len) };
    }
}

/// Pointer to the latest UTF-8 result stored in guest linear memory.
#[unsafe(no_mangle)]
pub extern "C" fn rulen_result_ptr() -> *const u8 {
    RESULT_BUF.with(|b| b.borrow().as_ptr())
}

/// Byte length of the latest UTF-8 result stored in guest linear memory.
#[unsafe(no_mangle)]
pub extern "C" fn rulen_result_len() -> usize {
    RESULT_BUF.with(|b| b.borrow().len())
}

/// Render Rulen/Mermaid/DOT/JSON source into SVG. Returns `0` on success, `1` on parse error.
///
/// # Safety
/// `src_ptr..src_ptr+src_len` and `theme_ptr..theme_ptr+theme_len` must point to valid UTF-8 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rulen_render_svg(
    src_ptr: *const u8,
    src_len: usize,
    theme_ptr: *const u8,
    theme_len: usize,
    flags: u32, // bit 0 = autofix, bit 1 = sketch
) -> i32 {
    let src = if src_ptr.is_null() || src_len == 0 {
        ""
    } else {
        let slice = unsafe { std::slice::from_raw_parts(src_ptr, src_len) };
        std::str::from_utf8(slice).unwrap_or("")
    };
    let theme = if theme_ptr.is_null() || theme_len == 0 {
        ""
    } else {
        let slice = unsafe { std::slice::from_raw_parts(theme_ptr, theme_len) };
        std::str::from_utf8(slice).unwrap_or("")
    };
    let autofix = (flags & 1) != 0;
    let sketch = (flags & 2) != 0;

    match render_svg_from_source(src, theme, autofix, sketch) {
        Ok(svg) => {
            RESULT_BUF.with(|b| *b.borrow_mut() = svg.into_bytes());
            0
        }
        Err(err) => {
            RESULT_BUF.with(|b| *b.borrow_mut() = err.into_bytes());
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_abi_renders_svg_and_eval_cleanly() {
        let src = b"flowchart LR\n  A[Client] --> B[(DB)]";
        let theme = b"vercel-mono";
        let rc = unsafe {
            rulen_render_svg(src.as_ptr(), src.len(), theme.as_ptr(), theme.len(), 1)
        };
        assert_eq!(rc, 0);
        let len = rulen_result_len();
        let ptr = rulen_result_ptr();
        let svg = unsafe { std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap() };
        assert!(svg.starts_with("<svg") && svg.contains("Client") && svg.contains("DB"));

        let ev = eval_json_from_source("a -> b: \"ok\"", true).unwrap();
        assert!(ev.contains("\"score\":"));
    }

    #[test]
    fn wasm_abi_handles_malformed_input_null_ptrs_and_alloc_round_trip() {
        let ptr = rulen_alloc(64);
        assert!(!ptr.is_null());
        unsafe { rulen_dealloc(ptr, 64) };
        unsafe { rulen_dealloc(std::ptr::null_mut(), 0) };

        // Null pointer input degrades cleanly without panic
        let rc_null = unsafe { rulen_render_svg(std::ptr::null(), 0, std::ptr::null(), 0, 0) };
        assert_eq!(rc_null, 0);

        // Broken JSON returns error status 1 with UTF-8 diagnostic in result buffer
        let bad = b"{\"nodes\": [}";
        let rc_err = unsafe {
            rulen_render_svg(bad.as_ptr(), bad.len(), std::ptr::null(), 0, 0)
        };
        assert_eq!(rc_err, 1);
        let len = rulen_result_len();
        let err_str = unsafe {
            std::str::from_utf8(std::slice::from_raw_parts(rulen_result_ptr(), len)).unwrap()
        };
        assert!(!err_str.is_empty());
    }
}
