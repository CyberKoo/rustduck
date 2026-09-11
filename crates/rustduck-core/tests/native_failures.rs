use std::num::NonZeroUsize;
use std::rc::Rc;
use std::sync::Arc;

use rustduck_core::{
    BitRateConfidence, DuckContext, Error, HostState, MemoryInput, MemoryQueuePolicy,
    NativeExceptionKind, ProcessorConfig, ProcessorInput, Report, SystemMonitor, TS_PACKET_SIZE,
    TSAnalyzer, TSProcessor,
};
use rustduck_sys::bridge::ffi;

const PROCESSOR_REGISTER_HANDLER: i32 = 6;
const PROCESSOR_START: i32 = 7;
const MONITOR_START: i32 = 13;
const ANALYZER_FEED: i32 = 16;
const ANALYZER_SNAPSHOT: i32 = 17;
const ANALYZER_RESET: i32 = 18;
const ANALYZER_SET_BITRATE_HINT: i32 = 19;

struct FailureHook;

impl FailureHook {
    fn standard(point: i32) -> Self {
        ffi::rustduck_test_set_failure(point, 0, false).expect("install failure hook");
        Self
    }

    fn unknown(point: i32) -> Self {
        ffi::rustduck_test_set_failure(point, 0, true).expect("install failure hook");
        Self
    }
}

impl Drop for FailureHook {
    fn drop(&mut self) {
        let _ = ffi::rustduck_test_clear_failure();
    }
}

fn input() -> Arc<MemoryInput> {
    MemoryInput::new(
        NonZeroUsize::new(TS_PACKET_SIZE).expect("packet capacity"),
        MemoryQueuePolicy::Drop,
    )
    .expect("input")
}

#[test]
fn injected_processor_registration_exception_fails_and_retains_the_lease() {
    let _hook = FailureHook::standard(PROCESSOR_REGISTER_HANDLER);
    let report = Report::null().expect("report");
    let input = input();
    let mut processor = TSProcessor::new(report).expect("processor");
    let error = processor
        .start(&ProcessorConfig {
            input: Some(ProcessorInput::Memory(Arc::clone(&input))),
            ..ProcessorConfig::default()
        })
        .expect_err("injected registration failure");
    assert!(matches!(
        error,
        Error::NativeException {
            operation: "TSProcessor::register_input",
            kind: NativeExceptionKind::Standard,
        }
    ));
    assert_eq!(processor.state(), HostState::Failed);
    assert!(matches!(input.push(&[]), Err(Error::QueueAborted { .. })));
    drop(processor);
    assert!(matches!(input.push(&[]), Err(Error::QueueAborted { .. })));
}

#[test]
fn injected_processor_start_unknown_exception_becomes_failed_state() {
    let _hook = FailureHook::unknown(PROCESSOR_START);
    let report = Report::null().expect("report");
    let mut processor = TSProcessor::new(report).expect("processor");
    let error = processor
        .start(&ProcessorConfig::default())
        .expect_err("injected start failure");
    assert!(matches!(
        error,
        Error::NativeException {
            operation: "TSProcessor::start",
            kind: NativeExceptionKind::Unknown,
        }
    ));
    assert_eq!(processor.state(), HostState::Failed);
}

#[test]
fn injected_analyzer_feed_exception_resets_the_partial_window() {
    let report = Report::null().expect("report");
    let context = DuckContext::new(report).expect("context");
    let mut analyzer = TSAnalyzer::new(context).expect("analyzer");
    analyzer
        .feed(&[0x47; TS_PACKET_SIZE])
        .expect("initial feed");
    let _hook = FailureHook::standard(ANALYZER_FEED);

    assert!(matches!(
        analyzer.feed(&[0x47; TS_PACKET_SIZE]),
        Err(Error::NativeException {
            operation: "TSAnalyzer::feed",
            kind: NativeExceptionKind::Standard,
        })
    ));
    assert_eq!(
        analyzer
            .snapshot()
            .expect("snapshot after failed feed")
            .summary
            .packet_count,
        0
    );
}

#[test]
fn injected_analyzer_reset_exception_poison_analyzer() {
    let report = Report::null().expect("report");
    let context = DuckContext::new(report).expect("context");
    let mut analyzer = TSAnalyzer::new(context).expect("analyzer");
    let _hook = FailureHook::standard(ANALYZER_RESET);

    assert!(matches!(
        analyzer.reset(),
        Err(Error::NativeException {
            operation: "TSAnalyzer::reset",
            kind: NativeExceptionKind::Standard,
        })
    ));
    assert!(matches!(
        analyzer.feed(&[0x47; TS_PACKET_SIZE]),
        Err(Error::InvalidState {
            object: "TSAnalyzer",
            operation: "feed",
            state: "failed",
        })
    ));
    assert!(matches!(
        analyzer.snapshot(),
        Err(Error::InvalidState {
            object: "TSAnalyzer",
            operation: "snapshot",
            state: "failed",
        })
    ));
    assert!(matches!(
        analyzer.reset(),
        Err(Error::InvalidState {
            object: "TSAnalyzer",
            operation: "reset",
            state: "failed",
        })
    ));
}

#[test]
fn injected_analyzer_snapshot_exception_returns_no_partial_report() {
    let report = Report::null().expect("report");
    let context = DuckContext::new(report).expect("context");
    let mut analyzer = TSAnalyzer::new(context).expect("analyzer");
    analyzer
        .feed(&[0x47; TS_PACKET_SIZE])
        .expect("feed test packet");
    let _hook = FailureHook::standard(ANALYZER_SNAPSHOT);

    assert!(matches!(
        analyzer.snapshot(),
        Err(Error::NativeException {
            operation: "TSAnalyzer::snapshot",
            kind: NativeExceptionKind::Standard,
        })
    ));
}

#[test]
fn injected_analyzer_bitrate_hint_exception_is_contained() {
    let report = Report::null().expect("report");
    let context = DuckContext::new(report).expect("context");
    let mut analyzer = TSAnalyzer::new(context).expect("analyzer");
    let _hook = FailureHook::standard(ANALYZER_SET_BITRATE_HINT);

    assert!(matches!(
        analyzer.set_bitrate_hint(8_000_000.0, BitRateConfidence::Override),
        Err(Error::NativeException {
            operation: "TSAnalyzer::set_bitrate_hint",
            kind: NativeExceptionKind::Standard,
        })
    ));
}

#[test]
fn injected_monitor_start_exception_becomes_failed_state() {
    let _hook = FailureHook::standard(MONITOR_START);
    let report = Report::null().expect("report");
    let mut monitor = SystemMonitor::new(Rc::clone(&report), None).expect("monitor");
    let error = monitor.start().expect_err("injected start failure");
    assert!(matches!(
        error,
        Error::NativeException {
            operation: "SystemMonitor::start",
            kind: NativeExceptionKind::Standard,
        }
    ));
    assert_eq!(monitor.state(), HostState::Failed);
}
