//! Preview engine: unix socket to the Swift host, program dispatch, window placement.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::{CFNumber, CFNumberRef};
use core_foundation::string::CFString;
use core_graphics::window::{
    kCGWindowBounds, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
    kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID, CGWindowListCopyWindowInfo,
};

fn cf_dict_f64(d: &CFDictionary<*const std::ffi::c_void, *const std::ffi::c_void>, key: &str) -> f64 {
    use core_foundation_sys::base::CFGetTypeID;
    use core_foundation_sys::dictionary::CFDictionaryGetValue;
    use core_foundation_sys::number::CFNumberGetTypeID;
    let k = CFString::new(key);
    let kp = k.as_concrete_TypeRef() as *const std::ffi::c_void;
    unsafe {
        let raw = CFDictionaryGetValue(d.as_concrete_TypeRef(), kp);
        if raw.is_null() || CFGetTypeID(raw) != CFNumberGetTypeID() {
            return 0.0;
        }
        let n = CFNumber::wrap_under_get_rule(raw as CFNumberRef);
        n.to_f64().unwrap_or(0.0)
    }
}

/// All on-screen windows: (pid, (x, y, w, h), layer).
pub fn list_windows() -> Vec<(i32, (f64, f64, f64, f64), i32)> {
    let mut out = Vec::new();
    unsafe {
        let opts = kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements;
        let list = CGWindowListCopyWindowInfo(opts, 0);
        if list.is_null() {
            return out;
        }
        let array: core_foundation::array::CFArray<CFDictionary<CFString, CFType>> =
            core_foundation::array::CFArray::wrap_under_create_rule(list as _);
        for dict in array.iter() {
            let pid = dict
                .find(&unsafe { CFString::wrap_under_get_rule(kCGWindowOwnerPID) })
                .and_then(|v| v.downcast::<CFNumber>())
                .and_then(|n| n.to_i32());
            let layer = dict
                .find(&unsafe { CFString::wrap_under_get_rule(kCGWindowLayer) })
                .and_then(|v| v.downcast::<CFNumber>())
                .and_then(|n| n.to_i32())
                .unwrap_or(0);
            let frame = dict
                .find(&unsafe { CFString::wrap_under_get_rule(kCGWindowBounds) })
                .and_then(|v| v.downcast::<CFDictionary>())
                .map(|d| {
                    (
                        cf_dict_f64(&d, "X"),
                        cf_dict_f64(&d, "Y"),
                        cf_dict_f64(&d, "Width"),
                        cf_dict_f64(&d, "Height"),
                    )
                });
            if let (Some(pid), Some(frame)) = (pid, frame) {
                out.push((pid, frame, layer));
            }
        }
    }
    out
}

/// Frame of our own largest on-screen window, in screen coordinates (top-left origin).
pub fn own_window_frame() -> Option<(f64, f64, f64, f64)> {
    let pid = std::process::id() as i32;
    list_windows()
        .into_iter()
        .filter(|(p, _, layer)| *p == pid && *layer == 0)
        .map(|(_, f, _)| f)
        .max_by(|a, b| (a.2 * a.3).partial_cmp(&(b.2 * b.3)).unwrap())
}
