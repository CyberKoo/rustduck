//! Safe bridge handles retain native dependencies through dependent deletion.

use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use rustduck_sys::bridge::{self, ffi};

static INPUT_CALLS: AtomicUsize = AtomicUsize::new(0);
static OUTPUT_BYTES: AtomicUsize = AtomicUsize::new(0);
static WRITEBACK_FAILURES: AtomicUsize = AtomicUsize::new(0);

fn utf16(value: &str) -> Vec<u8> {
    std::iter::once(0xfeffu16)
        .chain(value.encode_utf16())
        .flat_map(u16::to_ne_bytes)
        .collect()
}

fn plugins(values: &[&str]) -> Vec<u8> {
    values
        .iter()
        .enumerate()
        .flat_map(|(index, value)| {
            let separator = (index != 0).then_some(0xffffu16).into_iter();
            separator
                .chain(std::iter::once(0xfeffu16))
                .chain(value.encode_utf16())
        })
        .flat_map(u16::to_ne_bytes)
        .collect()
}

fn report() -> cxx::UniquePtr<ffi::RustDuckReport> {
    ffi::rustduck_report_asynchronous(-1, true, false, 32).expect("asynchronous report")
}

fn processor_config(values: &[&str]) -> ffi::RustDuckProcessorConfig {
    ffi::RustDuckProcessorConfig {
        ignore_joint_termination: 0,
        buffer_size: 16 * 1024 * 1024,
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
        plugins: plugins(values),
    }
}

fn switcher_config(values: &[&str]) -> ffi::RustDuckInputSwitcherConfig {
    ffi::RustDuckInputSwitcherConfig {
        fast_switch: false,
        delayed_switch: false,
        terminate: true,
        reuse_port: false,
        first_input: 0,
        primary_input: -1,
        cycle_count: 1,
        buffered_packets: 512,
        max_input_packets: 0,
        max_output_packets: 0,
        sock_buffer: 0,
        remote_server_port: 0,
        receive_timeout: 0,
        event_udp_port: 0,
        event_ttl: 0,
        plugins: plugins(values),
        event_command: Vec::new(),
        event_udp_address: Vec::new(),
        event_local_address: Vec::new(),
    }
}

fn memory_callback(
    _: u32,
    _: &[u8],
    data: &[u8],
    _: usize,
    read_only: bool,
    _: u8,
) -> ffi::RustDuckMemoryCallbackResult {
    if read_only {
        OUTPUT_BYTES.fetch_add(data.len(), Ordering::SeqCst);
        return ffi::RustDuckMemoryCallbackResult {
            ok: true,
            data: Vec::new(),
        };
    }
    let data = if INPUT_CALLS.fetch_add(1, Ordering::SeqCst) == 0 {
        let mut packet = vec![0xff; 188];
        packet[..4].copy_from_slice(&[0x47, 0x1f, 0xff, 0x10]);
        packet
    } else {
        Vec::new()
    };
    ffi::RustDuckMemoryCallbackResult { ok: true, data }
}

fn oversized_writeback_callback(
    _: u32,
    _: &[u8],
    _: &[u8],
    data_max_size: usize,
    read_only: bool,
    _: u8,
) -> ffi::RustDuckMemoryCallbackResult {
    let data = if read_only {
        Vec::new()
    } else {
        vec![0xff; data_max_size + 188]
    };
    ffi::RustDuckMemoryCallbackResult { ok: true, data }
}

fn writeback_failure(_: u32) {
    WRITEBACK_FAILURES.fetch_add(1, Ordering::SeqCst);
    panic!("native memory writeback failed");
}

fn exercise(case: &str) {
    let report = report();
    match case {
        "report_context" => {
            let mut context = ffi::rustduck_context_new(&report).expect("context");
            drop(report);
            assert!(
                !ffi::rustduck_context_set_default_charset(
                    context.pin_mut(),
                    &utf16("rustduck-unknown-charset"),
                )
                .expect("charset rejection")
            );
            ffi::rustduck_context_add_standards(context.pin_mut(), 1).expect("standards");
            assert_ne!(
                ffi::rustduck_context_standards(&context).expect("standards") & 1,
                0
            );
        }
        "report_processor" => {
            let mut processor = ffi::rustduck_processor_new(&report).expect("processor");
            drop(report);
            let config = processor_config(&["test", "-I", "rustduck-unknown-plugin", "-O", "drop"]);
            assert!(
                !ffi::rustduck_processor_start(processor.pin_mut(), &config)
                    .expect("start rejection")
            );
        }
        "report_switcher" => {
            let mut switcher = ffi::rustduck_input_switcher_new(&report).expect("switcher");
            drop(report);
            let config = switcher_config(&["test", "-I", "rustduck-unknown-plugin", "-O", "drop"]);
            assert!(
                !ffi::rustduck_input_switcher_start(switcher.pin_mut(), &config)
                    .expect("start rejection")
            );
        }
        "report_monitor" => {
            let mut monitor = ffi::rustduck_system_monitor_new(&report, &[]).expect("monitor");
            drop(report);
            ffi::rustduck_system_monitor_start(monitor.pin_mut()).expect("start");
            ffi::rustduck_system_monitor_stop(monitor.pin_mut()).expect("stop");
            ffi::rustduck_system_monitor_wait(monitor.pin_mut()).expect("wait");
        }
        "context_section_file" => {
            let context = ffi::rustduck_context_new(&report).expect("context");
            let mut sections = ffi::rustduck_section_file_new(&context).expect("sections");
            drop(context);
            drop(report);
            assert!(
                !ffi::rustduck_section_file_load_xml(
                    sections.pin_mut(),
                    &utf16("<tsduck><rustduck-unknown-table/></tsduck>"),
                )
                .expect("XML rejection")
            );
            ffi::rustduck_section_file_clear(sections.pin_mut()).expect("clear");
            assert!(
                ffi::rustduck_section_file_to_binary(&sections)
                    .expect("binary")
                    .is_empty()
            );
        }
        "context_analyzer" => {
            let context = ffi::rustduck_context_new(&report).expect("context");
            let mut analyzer = ffi::rustduck_analyzer_new(&context).expect("analyzer");
            drop(context);
            drop(report);
            let mut packet = [0xff; 188];
            packet[..4].copy_from_slice(&[0x47, 0x1f, 0xff, 0x10]);
            ffi::rustduck_analyzer_feed(analyzer.pin_mut(), &packet).expect("feed");
            assert_eq!(
                ffi::rustduck_analyzer_snapshot(analyzer.pin_mut())
                    .expect("snapshot")
                    .summary
                    .packet_count,
                1
            );
            ffi::rustduck_analyzer_reset(analyzer.pin_mut()).expect("reset");
        }
        "processor_handlers" | "switcher_handlers" => {
            assert!(bridge::install_memory_callback_dispatcher(
                memory_callback,
                writeback_failure
            ));
            let handler = ffi::rustduck_memory_handler_new().expect("handler");
            let values = [
                "test",
                "-I",
                "memory",
                "--event-code",
                "42",
                "-O",
                "memory",
                "--event-code",
                "42",
            ];
            if case == "processor_handlers" {
                let mut processor = ffi::rustduck_processor_new(&report).expect("processor");
                ffi::rustduck_processor_register_input(processor.pin_mut(), &handler)
                    .expect("input handler");
                ffi::rustduck_processor_register_output(processor.pin_mut(), &handler)
                    .expect("output handler");
                drop(handler);
                drop(report);
                assert!(
                    ffi::rustduck_processor_start(processor.pin_mut(), &processor_config(&values))
                        .expect("start")
                );
                ffi::rustduck_processor_wait(processor.pin_mut()).expect("wait");
            } else {
                let mut switcher = ffi::rustduck_input_switcher_new(&report).expect("switcher");
                ffi::rustduck_input_switcher_register_input(switcher.pin_mut(), &handler)
                    .expect("input handler");
                ffi::rustduck_input_switcher_register_output(switcher.pin_mut(), &handler)
                    .expect("output handler");
                drop(handler);
                drop(report);
                assert!(
                    ffi::rustduck_input_switcher_start(
                        switcher.pin_mut(),
                        &switcher_config(&values)
                    )
                    .expect("start")
                );
                ffi::rustduck_input_switcher_wait(switcher.pin_mut()).expect("wait");
            }
            assert_eq!(INPUT_CALLS.load(Ordering::SeqCst), 2);
            assert_eq!(OUTPUT_BYTES.load(Ordering::SeqCst), 188);
        }
        "processor_writeback_panic_is_contained" => {
            assert!(bridge::install_memory_callback_dispatcher(
                oversized_writeback_callback,
                writeback_failure
            ));
            let handler = ffi::rustduck_memory_handler_new().expect("handler");
            let mut processor = ffi::rustduck_processor_new(&report).expect("processor");
            ffi::rustduck_processor_register_input(processor.pin_mut(), &handler)
                .expect("input handler");
            drop(handler);
            drop(report);
            let values = ["test", "-I", "memory", "--event-code", "42", "-O", "drop"];
            if ffi::rustduck_processor_start(processor.pin_mut(), &processor_config(&values))
                .is_ok()
            {
                let _ = ffi::rustduck_processor_wait(processor.pin_mut());
            }
            assert!(WRITEBACK_FAILURES.load(Ordering::SeqCst) > 0);
        }
        "drop_running_processor_terminates_without_hang" => {
            let mut processor = ffi::rustduck_processor_new(&report).expect("processor");
            drop(report);
            let config = processor_config(&["test", "-I", "null", "-O", "drop"]);
            assert!(
                ffi::rustduck_processor_start(processor.pin_mut(), &config)
                    .expect("start running processor")
            );
            drop(processor);
        }
        "drop_running_switcher_terminates_without_hang" => {
            let mut switcher = ffi::rustduck_input_switcher_new(&report).expect("switcher");
            drop(report);
            let config = switcher_config(&["test", "-I", "null", "-O", "drop"]);
            assert!(
                ffi::rustduck_input_switcher_start(switcher.pin_mut(), &config)
                    .expect("start running switcher")
            );
            drop(switcher);
        }
        _ => panic!("unknown ownership case"),
    }
}

#[test]
fn native_dependencies_outlive_bridge_handles() {
    if let Ok(case) = std::env::var("RUSTDUCK_OWNERSHIP_CASE") {
        let (done, completion) = mpsc::channel();
        thread::spawn(move || {
            if matches!(
                completion.recv_timeout(Duration::from_secs(10)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                eprintln!("native ownership test exceeded its completion timeout");
                std::process::exit(1);
            }
        });
        exercise(&case);
        done.send(()).expect("complete ownership case");
        return;
    }
    for case in [
        "report_context",
        "report_processor",
        "report_switcher",
        "report_monitor",
        "context_section_file",
        "context_analyzer",
        "processor_handlers",
        "switcher_handlers",
        "processor_writeback_panic_is_contained",
        "drop_running_processor_terminates_without_hang",
        "drop_running_switcher_terminates_without_hang",
    ] {
        let output = Command::new(std::env::current_exe().expect("test executable"))
            .args([
                "--exact",
                "native_dependencies_outlive_bridge_handles",
                "--nocapture",
            ])
            .env("RUSTDUCK_OWNERSHIP_CASE", case)
            .output()
            .expect("ownership subprocess");
        assert!(
            output.status.success(),
            "{case}: {}; stdout: {}; stderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
