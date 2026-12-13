#[path = "../build_support.rs"]
mod build_support;

use std::ffi::OsStr;

#[test]
fn rejects_control_characters_in_build_paths() {
    for value in [
        "/opt/tsduck\ncargo:rustc-link-arg=-Wl,-rpath,/tmp/injected",
        "/opt/tsduck\rcargo:rustc-link-lib=dylib=injected",
        "/opt/tsduck\tbad",
        "/opt/tsduck\0bad",
        "/opt/tsduck\u{7f}",
    ] {
        let error = build_support::validate_path("TSDUCK_LIBRARY_DIR", OsStr::new(value))
            .expect_err("control characters must be rejected");
        assert!(error.contains("TSDUCK_LIBRARY_DIR"));
        assert!(error.contains("control character"));
    }
}

#[test]
fn rejects_empty_and_non_utf8_build_paths() {
    assert!(build_support::validate_path("TSDUCK_PREFIX", OsStr::new("")).is_err());

    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        assert!(
            build_support::validate_path("TSDUCK_PREFIX", OsStr::from_bytes(b"/opt/\xff")).is_err()
        );
    }
}

#[test]
fn accepts_plain_paths_and_preserves_spaces() {
    for value in ["/usr/lib", "/opt/TS Duck"] {
        let path = build_support::validate_path("TSDUCK_LIBRARY_DIR", OsStr::new(value))
            .expect("plain installation path");
        let search = build_support::link_search(&path);
        let rpath = build_support::rpath(&path);
        assert!(!search.chars().any(char::is_control));
        assert!(!rpath.chars().any(char::is_control));
        assert!(search.starts_with("cargo:rustc-link-search=native="));
        assert!(rpath.starts_with("cargo:rustc-link-arg=-Wl,-rpath,"));
    }
}

#[test]
fn rejects_control_characters_in_tsconfig_values() {
    for value in ["tsduck\nrustc-link-lib=dylib=injected", "tsduck\r", ""] {
        assert!(build_support::validate_flag("tsconfig --libs", value).is_err());
    }
    assert!(build_support::validate_flag("tsconfig --libs", "tsduck").is_ok());
}

#[test]
fn rejects_commas_in_rpath_directives() {
    let path = build_support::validate_path(
        "TSDUCK_LIBRARY_DIR",
        OsStr::new("/opt/tsduck,-rpath,/injected"),
    )
    .expect("comma path has no control chars");
    let error = build_support::checked_rpath("TSDUCK_LIBRARY_DIR", &path)
        .expect_err("comma in -Wl,-rpath must be rejected");
    assert!(error.contains("comma"));
    assert!(
        build_support::checked_rpath("TSDUCK_LIBRARY_DIR", std::path::Path::new("/opt/TS Duck"))
            .is_ok()
    );
}
