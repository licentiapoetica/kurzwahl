//! Raw, unsafe bindings to pjsua (pjproject's high level SIP user agent API).
#![allow(non_upper_case_globals, non_camel_case_types, non_snake_case, dead_code)]
#![allow(clippy::all, unnecessary_transmutes, unsafe_op_in_unsafe_fn)]

include!(concat!(env!("OUT_DIR"), "/bindings.rs"));


/// `pj_str()` is an inline function in C, so bindgen does not emit it.
///
/// # Safety
/// The returned `pj_str_t` borrows `s`; it must not outlive it.
#[inline]
pub unsafe fn pj_str_from(s: &std::ffi::CStr) -> pj_str_t {
    pj_str_t {
        ptr: s.as_ptr() as *mut _,
        slen: s.to_bytes().len() as _,
    }
}

/// Borrows a `pj_str_t` as UTF-8 (lossy) text.
///
/// # Safety
/// `s.ptr` must be valid for `s.slen` bytes or `s.slen` must be 0.
pub unsafe fn pj_to_string(s: &pj_str_t) -> String {
    if s.ptr.is_null() || s.slen <= 0 {
        return String::new();
    }
    let bytes = std::slice::from_raw_parts(s.ptr as *const u8, s.slen as usize);
    String::from_utf8_lossy(bytes).into_owned()
}
