use rustduck_sys::bridge::ffi;

fn analyzer() -> cxx::UniquePtr<ffi::RustDuckTSAnalyzer> {
    let report = ffi::rustduck_report_null().expect("null report");
    let context = ffi::rustduck_context_new(&report).expect("context");
    let analyzer = ffi::rustduck_analyzer_new(&context).expect("analyzer");
    drop(context);
    drop(report);
    analyzer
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
