use rustduck_sys::bridge::{self, ffi};

fn analyzer() -> cxx::UniquePtr<ffi::RustDuckTSAnalyzer> {
    let report = ffi::rustduck_report_null().expect("null report");
    let context = ffi::rustduck_context_new(&report).expect("context");
    let analyzer = ffi::rustduck_analyzer_new(&context).expect("analyzer");
    drop(context);
    drop(report);
    analyzer
}

fn memory_dispatcher_a(
    _: u32,
    _: &[u8],
    _: &[u8],
    _: usize,
    _: bool,
    _: u8,
) -> ffi::RustDuckMemoryCallbackResult {
    ffi::RustDuckMemoryCallbackResult {
        ok: true,
        data: Vec::new(),
    }
}

fn memory_dispatcher_b(
    _: u32,
    _: &[u8],
    _: &[u8],
    _: usize,
    _: bool,
    _: u8,
) -> ffi::RustDuckMemoryCallbackResult {
    ffi::RustDuckMemoryCallbackResult {
        ok: false,
        data: Vec::new(),
    }
}

fn writeback_reporter_a(_: u32) {}

fn writeback_reporter_b(_: u32) {
    std::hint::black_box(1usize);
}

fn report_dispatcher_a(_: i32, _: &[u8], _: bool) {}

fn report_dispatcher_b(_: i32, _: &[u8], _: bool) {
    std::hint::black_box(2usize);
}

fn unaligned_utf16(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xAA];
    bytes.extend(
        std::iter::once(0xfeffu16)
            .chain(text.encode_utf16())
            .flat_map(u16::to_ne_bytes),
    );
    bytes
}

#[test]
fn bitrate_hint_rejects_non_finite_and_negative_values() {
    let mut analyzer = analyzer();
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, f64::MIN] {
        assert!(
            ffi::rustduck_analyzer_set_bitrate_hint(analyzer.pin_mut(), value, 5).is_err(),
            "bitrate {value} must be rejected"
        );
    }
    for value in [0.0, -0.0, 1.0, 8_000_000.0, 1e308] {
        ffi::rustduck_analyzer_set_bitrate_hint(analyzer.pin_mut(), value, 5)
            .expect("finite non-negative bitrate");
    }
}

#[test]
fn analyzer_rejects_out_of_domain_confidence_and_unaligned_packets() {
    let mut analyzer = analyzer();
    for confidence in [6, u8::MAX] {
        assert!(
            ffi::rustduck_analyzer_set_bitrate_hint(analyzer.pin_mut(), 1.0, confidence).is_err()
        );
    }
    assert!(ffi::rustduck_analyzer_feed(analyzer.pin_mut(), &[0; 187]).is_err());
}

#[test]
fn section_file_rejects_out_of_domain_crc_validation_mode() {
    let report = ffi::rustduck_report_null().expect("null report");
    let context = ffi::rustduck_context_new(&report).expect("context");
    let mut sections = ffi::rustduck_section_file_new(&context).expect("section file");

    for invalid in [i32::MIN, -1, 3, 42, i32::MAX] {
        assert!(
            ffi::rustduck_section_file_set_crc_validation(sections.pin_mut(), invalid).is_err(),
            "CRC mode {invalid} must be rejected"
        );
    }
    for valid in [0, 1, 2] {
        ffi::rustduck_section_file_set_crc_validation(sections.pin_mut(), valid)
            .expect("valid CRC mode");
    }
}

#[test]
fn utf16_bridge_accepts_unaligned_even_slices_and_rejects_odd_slices() {
    let report = ffi::rustduck_report_null().expect("null report");
    let mut context = ffi::rustduck_context_new(&report).expect("context");

    let message = unaligned_utf16("unaligned-log");
    assert_eq!(message[1..].as_ptr() as usize % align_of::<u16>(), 1);
    ffi::rustduck_report_log(&report, -1, &message[1..]).expect("unaligned even UTF-16 log");
    assert!(ffi::rustduck_report_log(&report, -1, &message[1..4]).is_err());

    let charset = unaligned_utf16("UTF-8");
    assert!(
        ffi::rustduck_context_set_default_charset(context.pin_mut(), &charset[1..])
            .expect("unaligned UTF-16 charset")
    );
    assert!(ffi::rustduck_context_set_default_charset(context.pin_mut(), &charset[1..4]).is_err());

    let monitor = ffi::rustduck_system_monitor_new(&report, &[]).expect("default monitor");
    drop(monitor);
    assert!(ffi::rustduck_system_monitor_new(&report, &message[1..4]).is_err());
}

#[test]
fn install_dispatchers_reject_mismatched_handlers() {
    assert!(bridge::install_memory_callback_dispatcher(
        memory_dispatcher_a,
        writeback_reporter_a
    ));
    assert!(bridge::install_memory_callback_dispatcher(
        memory_dispatcher_a,
        writeback_reporter_a
    ));
    assert!(!bridge::install_memory_callback_dispatcher(
        memory_dispatcher_b,
        writeback_reporter_a
    ));
    assert!(!bridge::install_memory_callback_dispatcher(
        memory_dispatcher_a,
        writeback_reporter_b
    ));

    assert!(bridge::install_report_callback_dispatcher(
        report_dispatcher_a
    ));
    assert!(bridge::install_report_callback_dispatcher(
        report_dispatcher_a
    ));
    assert!(!bridge::install_report_callback_dispatcher(
        report_dispatcher_b
    ));
}

#[test]
fn processor_and_switcher_bridge_reject_out_of_range_numeric_options() {
    let report = ffi::rustduck_report_null().expect("null report");
    let mut processor = ffi::rustduck_processor_new(&report).expect("processor");
    let bad_processor_config = ffi::RustDuckProcessorConfig {
        ignore_joint_termination: 0,
        buffer_size: -1,
        max_flushed_packets: 0,
        max_input_packets: 0,
        max_output_packets: 0,
        initial_input_packets: 0,
        add_input_stuffing_0: 0,
        add_input_stuffing_1: 0,
        add_start_stuffing: 0,
        add_stop_stuffing: 0,
        bitrate: 0,
        bitrate_adjust_interval: 5_000,
        receive_timeout: 0,
        log_plugin_index: false,
        plugins: Vec::new(),
    };
    assert!(ffi::rustduck_processor_start(processor.pin_mut(), &bad_processor_config).is_err());

    let mut switcher = ffi::rustduck_input_switcher_new(&report).expect("switcher");
    let mut bad_switcher_config = ffi::RustDuckInputSwitcherConfig {
        fast_switch: false,
        delayed_switch: false,
        terminate: true,
        reuse_port: false,
        first_input: 0,
        primary_input: -2,
        cycle_count: 1,
        buffered_packets: 0,
        max_input_packets: 0,
        max_output_packets: 0,
        sock_buffer: 0,
        remote_server_port: 0,
        receive_timeout: 0,
        event_udp_port: 0,
        event_ttl: 0,
        plugins: Vec::new(),
        event_command: Vec::new(),
        event_udp_address: Vec::new(),
        event_local_address: Vec::new(),
    };
    assert!(ffi::rustduck_input_switcher_start(switcher.pin_mut(), &bad_switcher_config).is_err());
    bad_switcher_config.primary_input = -1;
    bad_switcher_config.event_ttl = 300;
    assert!(ffi::rustduck_input_switcher_start(switcher.pin_mut(), &bad_switcher_config).is_err());
}
