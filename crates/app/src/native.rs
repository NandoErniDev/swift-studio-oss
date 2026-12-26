//! The live SwiftUI preview runs inside this process.
//!
//! `swift/PreviewHost` builds `libPreviewKit.dylib` (SwiftUI + the parser in
//! `PreviewCore`). The app loads it with `dlopen`, hands it the window's AppKit
//! view, and the kit adds a real `NSHostingView` on top of that view. Clicks,
//! keys, scrolling and animations are then handled by SwiftUI itself, so no
//! synthesized events are involved.

use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};

type AttachFn = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
type SetSourceFn = unsafe extern "C" fn(*mut c_void, *const c_char, bool) -> i32;
type SetProjectFn = unsafe extern "C" fn(*mut c_void, *const c_char);
type SetGeometryFn =
    unsafe extern "C" fn(*mut c_void, f64, f64, f64, f64, f64, f64, f64, f64, i32, bool, bool);
type StatusFn = unsafe extern "C" fn(*mut c_void, *mut c_char, i32) -> i32;
type SetCallbackFn =
    unsafe extern "C" fn(*mut c_void, *mut c_void, Option<unsafe extern "C" fn(*mut c_void)>);
type DetachFn = unsafe extern "C" fn(*mut c_void);

const RTLD_NOW: i32 = 2;

extern "C" {
    fn dlopen(filename: *const c_char, flag: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> i32;
}

/// The kit's folder panel. `NSOpenPanel` is started with a sheet, which returns
/// at once. The chosen path comes back on the main thread through the channel.
type OpenFolderFn =
    unsafe extern "C" fn(*mut c_void, *const c_char, FolderCallback, *mut c_void) -> bool;
type FolderCallback = unsafe extern "C" fn(*mut c_void, *const c_char);

unsafe extern "C" fn folder_panel_callback(context: *mut c_void, path: *const c_char) {
    if context.is_null() {
        return;
    }
    let sender = Box::from_raw(context as *mut async_channel::Sender<Option<PathBuf>>);
    let value = if path.is_null() {
        None
    } else {
        Some(PathBuf::from(CStr::from_ptr(path).to_string_lossy().into_owned()))
    };
    let _ = sender.try_send(value);
}

/// Where the preview sits and how it looks.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub x: f64,
    pub y: f64,
    pub points_width: f64,
    pub points_height: f64,
    pub zoom: f64,
    pub radius: f64,
    pub safe_top: f64,
    pub safe_bottom: f64,
    /// 0 none, 1 Dynamic Island, 2 notch.
    pub chrome: i32,
    pub home: bool,
    pub dark: bool,
}

/// One attached preview.
pub struct PreviewKit {
    library: *mut c_void,
    handle: *mut c_void,
    set_source: SetSourceFn,
    set_project: SetProjectFn,
    set_geometry: SetGeometryFn,
    status: StatusFn,
    set_callback: SetCallbackFn,
    set_quit_callback: SetCallbackFn,
    open_folder: OpenFolderFn,
    detach: DetachFn,
}

// The kit is only used from the window thread.
unsafe impl Send for PreviewKit {}

impl PreviewKit {
    /// Load the dylib and attach a preview to `view` (an `NSView` pointer).
    pub fn attach(view: *mut c_void) -> Option<Self> {
        let path = find_kit()?;
        let file = CString::new(path.to_string_lossy().as_bytes()).ok()?;
        let library = unsafe { dlopen(file.as_ptr(), RTLD_NOW) };
        if library.is_null() {
            return None;
        }
        unsafe {
            let symbol = |name: &str| -> Option<*mut c_void> {
                let name = CString::new(name).ok()?;
                let pointer = dlsym(library, name.as_ptr());
                if pointer.is_null() { None } else { Some(pointer) }
            };
            let attach: AttachFn = std::mem::transmute(symbol("preview_attach")?);
            let set_source: SetSourceFn = std::mem::transmute(symbol("preview_set_source")?);
            let set_project: SetProjectFn = std::mem::transmute(symbol("preview_set_project")?);
            let set_geometry: SetGeometryFn = std::mem::transmute(symbol("preview_set_geometry")?);
            let status: StatusFn = std::mem::transmute(symbol("preview_status")?);
            let set_callback: SetCallbackFn = std::mem::transmute(symbol("preview_set_callback")?);
            let set_quit_callback: SetCallbackFn =
                std::mem::transmute(symbol("preview_set_quit_callback")?);
            let open_folder: OpenFolderFn = std::mem::transmute(symbol("preview_open_folder")?);
            let detach: DetachFn = std::mem::transmute(symbol("preview_detach")?);

            let handle = attach(view);
            if handle.is_null() {
                dlclose(library);
                return None;
            }
            Some(Self {
                library,
                handle,
                set_source,
                set_project,
                set_geometry,
                status,
                set_callback,
                set_quit_callback,
                open_folder,
                detach,
            })
        }
    }

    /// Parse the source and show it. Returns the node count, or -1 on a parse error.
    pub fn set_source(&self, source: &str, dark: bool) -> i32 {
        let Ok(text) = CString::new(source) else { return -1 };
        unsafe { (self.set_source)(self.handle, text.as_ptr(), dark) }
    }

    /// The project folder, so sample data in a JSON file can be read.
    pub fn set_project(&self, root: &Path) {
        let Ok(text) = CString::new(root.to_string_lossy().as_bytes()) else {
            return;
        };
        unsafe { (self.set_project)(self.handle, text.as_ptr()) }
    }

    pub fn set_geometry(&self, geometry: Geometry) {
        unsafe {
            (self.set_geometry)(
                self.handle,
                geometry.x,
                geometry.y,
                geometry.points_width,
                geometry.points_height,
                geometry.zoom,
                geometry.radius,
                geometry.safe_top,
                geometry.safe_bottom,
                geometry.chrome,
                geometry.home,
                geometry.dark,
            );
        }
    }

    /// JSON: `{ "ok": true, "error": "", "nodes": 12, "state": { "taps": "2" } }`
    pub fn status(&self) -> String {
        let mut buffer = vec![0 as c_char; 8192];
        let written = unsafe { (self.status)(self.handle, buffer.as_mut_ptr(), buffer.len() as i32) };
        if written <= 0 {
            return String::new();
        }
        let bytes: Vec<u8> = buffer[..written as usize]
            .iter()
            .map(|value| *value as u8)
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// Show the real macOS folder panel as a sheet on the app window.
    /// Returns false when the panel could not start.
    pub fn open_folder(
        &self,
        start: &Path,
        sender: async_channel::Sender<Option<PathBuf>>,
    ) -> bool {
        let Ok(start) = CString::new(start.to_string_lossy().as_bytes()) else {
            return false;
        };
        let context = Box::into_raw(Box::new(sender)) as *mut c_void;
        let started = unsafe {
            (self.open_folder)(self.handle, start.as_ptr(), folder_panel_callback, context)
        };
        if !started {
            // The panel never opened, so nobody will call the handler.
            unsafe { drop(Box::from_raw(context as *mut async_channel::Sender<Option<PathBuf>>)) };
        }
        started
    }

    /// Called on the window thread whenever the preview state changes.
    pub fn set_change_sender(&self, sender: async_channel::Sender<()>) {
        let context = Box::into_raw(Box::new(sender)) as *mut c_void;
        unsafe { (self.set_callback)(self.handle, context, Some(change_callback)) };
    }

    /// Called on the window thread when ⌘Q is pressed inside the preview.
    pub fn set_quit_sender(&self, sender: async_channel::Sender<()>) {
        let context = Box::into_raw(Box::new(sender)) as *mut c_void;
        unsafe { (self.set_quit_callback)(self.handle, context, Some(change_callback)) };
    }
}

unsafe extern "C" fn change_callback(context: *mut c_void) {
    if context.is_null() {
        return;
    }
    let sender = &*(context as *const async_channel::Sender<()>);
    let _ = sender.try_send(());
}

impl Drop for PreviewKit {
    fn drop(&mut self) {
        unsafe {
            (self.detach)(self.handle);
            dlclose(self.library);
        }
    }
}

/// Look for the built kit next to the binary or in the checkout.
pub fn find_kit() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("SWIFTSTUDIO_PREVIEW_KIT") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("libPreviewKit.dylib"));
            let mut base = dir.to_path_buf();
            for _ in 0..5 {
                candidates.push(base.join("swift/PreviewHost/.build/release/libPreviewKit.dylib"));
                if !base.pop() {
                    break;
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("swift/PreviewHost/.build/release/libPreviewKit.dylib"));
    }
    candidates.into_iter().find(|path| path.is_file())
}
