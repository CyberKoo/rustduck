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
