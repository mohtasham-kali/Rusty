use crate::memory::RustyValue;
use crate::python::PythonBridge;
use crate::runtime::RustyRuntime;
use std::ffi::{c_char, c_int, CStr, CString};

/// Clean C-compatible ABI (`extern "C"`) functions for future Flutter (`dart:ffi`),
/// Electron (`napi-rs`), or WebAssembly integration.
#[repr(C)]
pub struct RustyValueHandle {
    pub inner: RustyValue,
}

#[no_mangle]
pub extern "C" fn rusty_runtime_new() -> *mut RustyRuntime {
    let rt = Box::new(RustyRuntime::new());
    Box::into_raw(rt)
}

/// # Safety
/// `rt` must be a valid pointer returned by `rusty_runtime_new` or null.
#[no_mangle]
pub unsafe extern "C" fn rusty_runtime_free(rt: *mut RustyRuntime) {
    if !rt.is_null() {
        drop(Box::from_raw(rt));
    }
}

#[no_mangle]
pub extern "C" fn rusty_is_python_loaded() -> c_int {
    if PythonBridge::is_initialized() {
        1
    } else {
        0
    }
}

/// # Safety
/// `rt`, `code`, and non-null `out_err` must be valid pointers.
#[no_mangle]
pub unsafe extern "C" fn rusty_eval(
    rt: *mut RustyRuntime,
    code: *const c_char,
    out_err: *mut *mut c_char,
) -> *mut RustyValueHandle {
    if rt.is_null() || code.is_null() {
        return std::ptr::null_mut();
    }

    let c_str = CStr::from_ptr(code);
    let code_str = match c_str.to_str() {
        Ok(s) => s,
        Err(e) => {
            if !out_err.is_null() {
                let err_c = CString::new(format!("Invalid UTF-8: {}", e)).unwrap();
                *out_err = err_c.into_raw();
            }
            return std::ptr::null_mut();
        }
    };

    let runtime = &mut *rt;
    match crate::execute_source(code_str, runtime, false) {
        Ok(val) => {
            let handle = Box::new(RustyValueHandle { inner: val });
            Box::into_raw(handle)
        }
        Err(e) => {
            if !out_err.is_null() {
                let err_c = CString::new(e).unwrap();
                *out_err = err_c.into_raw();
            }
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `rt`, `path`, and non-null `out_err` must be valid pointers.
#[no_mangle]
pub unsafe extern "C" fn rusty_run_file(
    rt: *mut RustyRuntime,
    path: *const c_char,
    out_err: *mut *mut c_char,
) -> c_int {
    if rt.is_null() || path.is_null() {
        return -1;
    }

    let c_path = CStr::from_ptr(path);
    let path_str = match c_path.to_str() {
        Ok(s) => s,
        Err(e) => {
            if !out_err.is_null() {
                let err_c = CString::new(format!("Invalid path UTF-8: {}", e)).unwrap();
                *out_err = err_c.into_raw();
            }
            return -1;
        }
    };

    let content = match std::fs::read_to_string(path_str) {
        Ok(c) => c,
        Err(e) => {
            if !out_err.is_null() {
                let err_c =
                    CString::new(format!("Cannot read file '{}': {}", path_str, e)).unwrap();
                *out_err = err_c.into_raw();
            }
            return -1;
        }
    };

    let runtime = &mut *rt;
    match crate::execute_source(&content, runtime, true) {
        Ok(_) => 0,
        Err(e) => {
            if !out_err.is_null() {
                let err_c = CString::new(e).unwrap();
                *out_err = err_c.into_raw();
            }
            -1
        }
    }
}

/// # Safety
/// `val` must be a valid pointer returned by `rusty_eval` or null.
#[no_mangle]
pub unsafe extern "C" fn rusty_value_to_json(val: *const RustyValueHandle) -> *mut c_char {
    if val.is_null() {
        return std::ptr::null_mut();
    }
    let handle = &*val;
    let json_val = handle.inner.to_json();
    let s = serde_json::to_string(&json_val).unwrap_or_default();
    CString::new(s).unwrap().into_raw()
}

/// # Safety
/// `val` must be a valid pointer returned by `rusty_eval` or null.
#[no_mangle]
pub unsafe extern "C" fn rusty_value_free(val: *mut RustyValueHandle) {
    if !val.is_null() {
        drop(Box::from_raw(val));
    }
}

/// # Safety
/// `s` must be a valid CString pointer returned by this library or null.
#[no_mangle]
pub unsafe extern "C" fn rusty_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

/// Inspects `ip` and `payload` through the Rusty firewall (rate limit + SQLi/XSS/traversal).
/// Returns: `0` = allow, `1` = rate limited, `2` = blocked payload, `-1` = invalid pointer/UTF-8.
///
/// # Safety
/// `ip` and `payload` must be valid null-terminated UTF-8 C strings.
#[no_mangle]
pub unsafe extern "C" fn rusty_firewall_inspect(
    ip: *const c_char,
    payload: *const c_char,
) -> c_int {
    if ip.is_null() || payload.is_null() {
        return -1;
    }
    let Ok(ip_str) = CStr::from_ptr(ip).to_str() else {
        return -1;
    };
    let Ok(payload_str) = CStr::from_ptr(payload).to_str() else {
        return -1;
    };

    match crate::security::firewall_check(ip_str, payload_str) {
        crate::security::SecurityDecision::Allow => 0,
        crate::security::SecurityDecision::RateLimited { .. } => 1,
        crate::security::SecurityDecision::Blocked { .. } => 2,
    }
}

/// Checks only the payload for SQL injection, XSS, and path traversal (without modifying rate limits).
/// Returns: `0` = allow, `2` = blocked payload, `-1` = invalid pointer/UTF-8.
///
/// # Safety
/// `payload` must be a valid null-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn rusty_waf_inspect_payload(payload: *const c_char) -> c_int {
    if payload.is_null() {
        return -1;
    }
    let Ok(payload_str) = CStr::from_ptr(payload).to_str() else {
        return -1;
    };
    match crate::security::inspect_payload(payload_str) {
        crate::security::SecurityDecision::Allow => 0,
        _ => 2,
    }
}
