#![cfg(feature = "native_test_hooks")]

use rustduck_sys::bridge::ffi;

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

#[test]
fn bridge_contains_standard_native_exceptions() {
    let error = ffi::rustduck_test_throw_standard().expect_err("test hook must throw");
    assert_eq!(error.what(), "rustduck:standard-exception");
}

#[test]
fn bridge_contains_unknown_native_exceptions() {
    let error = ffi::rustduck_test_throw_unknown().expect_err("test hook must throw");
    assert_eq!(error.what(), "rustduck:unknown-exception");
}

#[test]
fn report_owner_creation_is_all_or_nothing() {
    let report = ffi::rustduck_report_null().expect("null report owner");
    assert!(!report.is_null());

    let _hook = FailureHook::standard(1);
    let Err(error) = ffi::rustduck_report_null() else {
        panic!("injected construction failure must not return an owner");
    };
    assert_eq!(error.what(), "rustduck:standard-exception");
}

#[test]
fn failure_hooks_are_thread_local_and_contain_unknown_exceptions() {
    let _hook = FailureHook::unknown(5);
    let report = ffi::rustduck_report_null().expect("report owner");
    let Err(error) = ffi::rustduck_processor_new(&report) else {
        panic!("injected processor construction failure must not return an owner");
    };
    assert_eq!(error.what(), "rustduck:unknown-exception");
}
