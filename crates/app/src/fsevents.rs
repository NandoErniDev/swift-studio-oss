//! File system events through FSEvents, so the app hears about changes
//! instead of asking for them every second.
//!
//! The stream sends the changed paths of a burst. The caller then looks at the
//! files it has open and rebuilds the preview when a Swift file changed.

use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};

/// `FSEventStreamCreateFlagFileEvents | FSEventStreamCreateFlagNoDefer`
const FLAGS: u32 = 0x10 | 0x2;
/// `kFSEventStreamEventIdSinceNow`
const SINCE_NOW: u64 = u64::MAX;

#[repr(C)]
struct StreamContext {
    version: isize,
    info: *mut c_void,
    retain: *const c_void,
    release: *const c_void,
    copy_description: *const c_void,
}

type StreamCallback = unsafe extern "C" fn(
    *const c_void,
    *mut c_void,
    usize,
    *mut c_void,
    *const u32,
    *const u64,
);

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    fn FSEventStreamCreate(
        allocator: *const c_void,
        callback: StreamCallback,
        context: *mut StreamContext,
        paths: *const c_void,
        since: u64,
        latency: f64,
        flags: u32,
    ) -> *const c_void;
    fn FSEventStreamSetDispatchQueue(stream: *const c_void, queue: *mut c_void);
    fn FSEventStreamStart(stream: *const c_void) -> bool;
    fn FSEventStreamStop(stream: *const c_void);
    fn FSEventStreamInvalidate(stream: *const c_void);
    fn FSEventStreamRelease(stream: *const c_void);
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithFileSystemRepresentation(
        allocator: *const c_void,
        path: *const c_char,
    ) -> *const c_void;
    fn CFArrayCreate(
        allocator: *const c_void,
        values: *const *const c_void,
        count: isize,
        callbacks: *const c_void,
    ) -> *const c_void;
    fn CFRelease(value: *const c_void);
    static kCFTypeArrayCallBacks: u8;
}

extern "C" {
    fn dispatch_queue_create(label: *const c_char, attributes: *const c_void) -> *mut c_void;
}

type PathSender = async_channel::Sender<Vec<PathBuf>>;

unsafe extern "C" fn on_events(
    _stream: *const c_void,
    info: *mut c_void,
    count: usize,
    paths: *mut c_void,
    _flags: *const u32,
    _ids: *const u64,
) {
    if info.is_null() || paths.is_null() {
        return;
    }
    // Without `UseCFTypes` the event paths are an array of C strings.
    let mut changed = Vec::with_capacity(count);
    let pointers = paths as *const *const c_char;
    for index in 0..count {
        let pointer = *pointers.add(index);
        if pointer.is_null() {
            continue;
        }
        let text = CStr::from_ptr(pointer).to_string_lossy();
        changed.push(PathBuf::from(text.into_owned()));
    }
    let sender = &*(info as *const PathSender);
    // A full channel already means "there is work to do".
    let _ = sender.try_send(changed);
}

/// A running FSEvents stream. Dropping it stops the stream.
pub struct Watcher {
    stream: *const c_void,
    // The stream keeps this pointer; the box must live as long as the stream.
    _sender: Box<PathSender>,
}

// The stream itself is only touched from `Drop`; the callback only uses the
// channel, which is thread safe.
unsafe impl Send for Watcher {}

impl Drop for Watcher {
    fn drop(&mut self) {
        unsafe {
            FSEventStreamStop(self.stream);
            FSEventStreamInvalidate(self.stream);
            FSEventStreamRelease(self.stream);
        }
    }
}

/// Watch `path` and everything below it. Returns `None` when the stream cannot
/// be created, so the caller can fall back to looking by hand.
pub fn watch(path: &Path, sender: PathSender) -> Option<Watcher> {
    let c_path = CString::new(path.to_string_lossy().as_bytes()).ok()?;
    unsafe {
        let cf_path = CFStringCreateWithFileSystemRepresentation(std::ptr::null(), c_path.as_ptr());
        if cf_path.is_null() {
            return None;
        }
        let values = [cf_path];
        let paths = CFArrayCreate(
            std::ptr::null(),
            values.as_ptr(),
            1,
            &kCFTypeArrayCallBacks as *const u8 as *const c_void,
        );
        CFRelease(cf_path);
        if paths.is_null() {
            return None;
        }

        let mut boxed = Box::new(sender);
        let info = &mut *boxed as *mut PathSender as *mut c_void;
        let mut context = StreamContext {
            version: 0,
            info,
            retain: std::ptr::null(),
            release: std::ptr::null(),
            copy_description: std::ptr::null(),
        };
        let stream = FSEventStreamCreate(
            std::ptr::null(),
            on_events,
            &mut context,
            paths,
            SINCE_NOW,
            0.15,
            FLAGS,
        );
        CFRelease(paths);
        if stream.is_null() {
            return None;
        }

        let label = CString::new("ch.naerdev.swiftstudio.fs").ok()?;
        let queue = dispatch_queue_create(label.as_ptr(), std::ptr::null());
        FSEventStreamSetDispatchQueue(stream, queue);
        if !FSEventStreamStart(stream) {
            FSEventStreamInvalidate(stream);
            FSEventStreamRelease(stream);
            return None;
        }
        Some(Watcher { stream, _sender: boxed })
    }
}
