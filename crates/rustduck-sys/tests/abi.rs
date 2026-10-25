use std::mem::{align_of, offset_of, size_of};

use rustduck_sys::raw::{self, InputSwitcherArgs, TSProcessorArgs};

#[test]
fn raw_declarations_match_the_native_tspy_mirror() {
    let layout = raw::tspy_abi_layout();

    assert_eq!(layout.tsduck_header_version_major, 3);
    assert_eq!(layout.tsduck_header_version_minor, 44);
    assert_eq!(layout.ts_processor_args_size, size_of::<TSProcessorArgs>());
    assert_eq!(
        layout.ts_processor_args_align,
        align_of::<TSProcessorArgs>()
    );
    assert_eq!(
        layout.ts_processor_args_offsets,
        [
            offset_of!(TSProcessorArgs, ignore_joint_termination),
            offset_of!(TSProcessorArgs, buffer_size),
            offset_of!(TSProcessorArgs, max_flushed_packets),
            offset_of!(TSProcessorArgs, max_input_packets),
            offset_of!(TSProcessorArgs, max_output_packets),
            offset_of!(TSProcessorArgs, initial_input_packets),
            offset_of!(TSProcessorArgs, add_input_stuffing_0),
            offset_of!(TSProcessorArgs, add_input_stuffing_1),
            offset_of!(TSProcessorArgs, add_start_stuffing),
            offset_of!(TSProcessorArgs, add_stop_stuffing),
            offset_of!(TSProcessorArgs, bitrate),
            offset_of!(TSProcessorArgs, bitrate_adjust_interval),
            offset_of!(TSProcessorArgs, receive_timeout),
            offset_of!(TSProcessorArgs, log_plugin_index),
            offset_of!(TSProcessorArgs, plugins),
            offset_of!(TSProcessorArgs, plugins_size),
        ]
    );
    assert_eq!(
        layout.input_switcher_args_size,
        size_of::<InputSwitcherArgs>()
    );
    assert_eq!(
        layout.input_switcher_args_align,
        align_of::<InputSwitcherArgs>()
    );
    assert_eq!(
        layout.input_switcher_args_offsets,
        [
            offset_of!(InputSwitcherArgs, fast_switch),
            offset_of!(InputSwitcherArgs, delayed_switch),
            offset_of!(InputSwitcherArgs, terminate),
            offset_of!(InputSwitcherArgs, reuse_port),
            offset_of!(InputSwitcherArgs, first_input),
            offset_of!(InputSwitcherArgs, primary_input),
            offset_of!(InputSwitcherArgs, cycle_count),
            offset_of!(InputSwitcherArgs, buffered_packets),
            offset_of!(InputSwitcherArgs, max_input_packets),
            offset_of!(InputSwitcherArgs, max_output_packets),
            offset_of!(InputSwitcherArgs, sock_buffer),
            offset_of!(InputSwitcherArgs, remote_server_port),
            offset_of!(InputSwitcherArgs, receive_timeout),
            offset_of!(InputSwitcherArgs, plugins),
            offset_of!(InputSwitcherArgs, plugins_size),
            offset_of!(InputSwitcherArgs, event_command),
            offset_of!(InputSwitcherArgs, event_command_size),
            offset_of!(InputSwitcherArgs, event_udp_addr),
            offset_of!(InputSwitcherArgs, event_udp_addr_size),
            offset_of!(InputSwitcherArgs, event_udp_port),
            offset_of!(InputSwitcherArgs, local_addr),
            offset_of!(InputSwitcherArgs, local_addr_size),
            offset_of!(InputSwitcherArgs, event_ttl),
        ]
    );
    assert_eq!(layout.uint32_size, size_of::<u32>());
    assert_eq!(layout.uint32_align, align_of::<u32>());
    assert_eq!(layout.size_t_size, size_of::<usize>());
    assert_eq!(layout.size_t_align, align_of::<usize>());
    assert_eq!(layout.bool_size, size_of::<bool>());
    assert_eq!(layout.bool_align, align_of::<bool>());
    assert_eq!(layout.long_size, size_of::<std::os::raw::c_long>());
    assert_eq!(layout.long_align, align_of::<std::os::raw::c_long>());
}

#[test]
fn header_constants_match_the_native_probe() {
    let layout = raw::tspy_abi_layout();
    assert_eq!(
        layout.tsduck_header_version_major,
        rustduck_sys::TSDUCK_HEADER_VERSION_MAJOR
    );
    assert_eq!(
        layout.tsduck_header_version_minor,
        rustduck_sys::TSDUCK_HEADER_VERSION_MINOR
    );
}

#[test]
fn linked_runtime_matches_the_supported_header_major_and_minor() {
    // TSDuck encodes versions as major * 10_000_000 + minor * 100_000 + commit.
    // SAFETY: this no-argument raw ABI query has no ownership or buffer contract.
    let runtime = unsafe { raw::tspyVersionInteger() };
    assert_eq!(
        runtime / 10_000_000,
        rustduck_sys::TSDUCK_HEADER_VERSION_MAJOR
    );
    assert_eq!(
        runtime / 100_000 % 100,
        rustduck_sys::TSDUCK_HEADER_VERSION_MINOR
    );
}

#[test]
fn utf16_callback_aliases_accept_the_upstream_function_shapes() {
    unsafe extern "C" fn log_callback(
        _: i32,
        _: *const raw::UChar,
        _: usize,
    ) -> *mut std::ffi::c_void {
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

    let _: raw::LogCallbackUtf16 = log_callback;
    let _: raw::PluginCallbackUtf16 = plugin_callback;
    assert_eq!(size_of::<raw::UChar>(), 2);
    assert_eq!(align_of::<raw::UChar>(), 2);
}

#[test]
fn argument_debug_output_redacts_native_pointers() {
    // SAFETY: both structures contain only integers and raw pointers, for which
    // an all-zero bit pattern is valid. Every field is initialized.
    let mut processor: TSProcessorArgs = unsafe { std::mem::zeroed() };
    // SAFETY: same field validity argument as above.
    let mut switcher: InputSwitcherArgs = unsafe { std::mem::zeroed() };
    let mut storage = [0_u8; 16];
    processor.plugins = storage.as_mut_ptr();
    switcher.plugins = storage.as_mut_ptr();
    switcher.event_command = storage.as_mut_ptr();
    switcher.event_udp_addr = storage.as_mut_ptr();
    switcher.local_addr = storage.as_mut_ptr();

    let processor_pointer = format!("{:p}", processor.plugins);
    let processor_debug = format!("{processor:?}");
    assert!(processor_debug.contains("plugins: non-null"));
    assert!(!processor_debug.contains(&processor_pointer));

    let switcher_debug = format!("{switcher:?}");
    assert!(switcher_debug.contains("plugins: non-null"));
    assert!(switcher_debug.contains("event_command: non-null"));
    assert!(switcher_debug.contains("event_udp_addr: non-null"));
    assert!(switcher_debug.contains("local_addr: non-null"));
    assert!(!switcher_debug.contains(&processor_pointer));

    processor.plugins = std::ptr::null_mut();
    assert!(format!("{processor:?}").contains("plugins: null"));
}
