use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use rustduck_sys::raw;

static LOG_CALLS: AtomicUsize = AtomicUsize::new(0);
static LOG_VALID: AtomicBool = AtomicBool::new(true);

unsafe extern "C" fn log_callback(
    _: i32,
    message: *const raw::UChar,
    message_bytes: usize,
) -> *mut std::ffi::c_void {
    LOG_CALLS.fetch_add(1, Ordering::SeqCst);
    if message.is_null() || message_bytes == 0 || message_bytes % 2 != 0 {
        LOG_VALID.store(false, Ordering::SeqCst);
        return std::ptr::null_mut();
    }
    // SAFETY: TSDuck supplies a live UTF-16 buffer for `message_bytes` during
    // this callback, and the checks above establish non-null, non-empty, and
    // complete code units. The slice does not outlive the callback.
    let _ = unsafe { std::slice::from_raw_parts(message, message_bytes / 2) };
    std::ptr::null_mut()
}

unsafe extern "C" fn plugin_callback(
    _: u32,
    _: *const raw::UChar,
    _: usize,
    _: usize,
    _: usize,
    _: usize,
    _: usize,
    _: usize,
    _: *const u8,
    _: usize,
    _: usize,
    _: bool,
    _: *mut std::ffi::c_void,
) -> bool {
    true
}

#[test]
fn utf16_constructors_link_and_dispatch_native_callbacks() {
    LOG_CALLS.store(0, Ordering::SeqCst);
    LOG_VALID.store(true, Ordering::SeqCst);

    // SAFETY: the callback has the declared native ABI and remains valid for
    // the process lifetime. The returned report is checked and deleted once.
    let report = unsafe { raw::tspyNewPySyncReportUtf16(log_callback, -1) };
    assert!(!report.is_null());
    let message = std::iter::once(0xfeff_u16)
        .chain("raw callback".encode_utf16())
        .flat_map(u16::to_ne_bytes)
        .collect::<Vec<_>>();
    // SAFETY: `report` is live, and `message` is a readable UTF-16 byte buffer
    // for the duration of this synchronous call.
    unsafe { raw::tspyLogReport(report, -1, message.as_ptr(), message.len()) };
    // SAFETY: this is the unique report owner, and logging is synchronous.
    unsafe { raw::tspyDeleteReport(report) };
    assert!(LOG_CALLS.load(Ordering::SeqCst) > 0);
    assert!(LOG_VALID.load(Ordering::SeqCst));

    // SAFETY: the callback has the declared native ABI and static lifetime.
    let handler = unsafe { raw::tspyNewPyPluginEventHandlerUtf16(plugin_callback) };
    assert!(!handler.is_null());
    // SAFETY: this is the unique handler owner.
    unsafe { raw::tspyDeletePyPluginEventHandler(handler) };

    // SAFETY: the callback has the declared native ABI and static lifetime.
    let report = unsafe { raw::tspyNewPyAsyncReportUtf16(log_callback, -1, true, 8) };
    assert!(!report.is_null());
    // SAFETY: terminate quiesces asynchronous logging before unique deletion.
    unsafe {
        raw::tspyTerminateAsyncReport(report);
        raw::tspyDeleteReport(report);
    }
}
