mod build_support;

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SUPPORTED_TSDUCK_MAJOR: u32 = 3;
const SUPPORTED_TSDUCK_MINOR: u32 = 44;

// This is the only native source manifest. CXX compilation, rerun directives,
// compile_commands.json, and source completeness validation derive from it.
const NATIVE_SOURCES: &[&str] = &[
    "native/abi_probe.cpp",
    "native/bridge/analyzer.cpp",
    "native/bridge/analyzer_pmt.cpp",
    "native/bridge/context.cpp",
    "native/bridge/input_switcher.cpp",
    "native/bridge/memory_handler.cpp",
    "native/bridge/memory_plugins.cpp",
    "native/bridge/processor.cpp",
    "native/bridge/report.cpp",
    "native/bridge/section_file.cpp",
    "native/bridge/system_monitor.cpp",
    "native/bridge/test_hooks.cpp",
];
const NATIVE_HEADERS: &[&str] = &[
    "native/abi_probe.h",
    "native/exception_boundary.h",
    "native/tspy.h",
    "native/bridge/analyzer.h",
    "native/bridge/analyzer_pmt.h",
    "native/bridge/common.h",
    "native/bridge/context.h",
    "native/bridge/input_switcher.h",
    "native/bridge/memory_handler.h",
    "native/bridge/memory_plugins.h",
    "native/bridge/processor.h",
    "native/bridge/report.h",
    "native/bridge/section_file.h",
    "native/bridge/system_monitor.h",
    "native/bridge/test_hooks.h",
];

#[derive(Debug)]
struct TsduckHeaderVersion {
    major: u32,
    minor: u32,
    path: PathBuf,
}

fn env_path(variable: &str) -> Option<PathBuf> {
    env::var_os(variable).map(|value| {
        build_support::validate_path(variable, &value).unwrap_or_else(|error| panic!("{error}"))
    })
}

fn has_explicit_tsduck_env() -> bool {
    env::var_os("TSDUCK_PREFIX").is_some()
        || env::var_os("TSDUCK_INCLUDE_DIR").is_some()
        || env::var_os("TSDUCK_LIBRARY_DIR").is_some()
}

fn command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value = stdout.trim();
    if value.is_empty() {
        return None;
    }
    let operation = format!("{program} {}", args.join(" "));
    build_support::validate_flag(&operation, value).unwrap_or_else(|error| panic!("{error}"));
    Some(value.to_owned())
}

fn parse_include_dirs(flags: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut pending_include = false;
    for flag in flags.split_whitespace() {
        if pending_include {
            dirs.push(PathBuf::from(flag));
            pending_include = false;
        } else if flag == "-I" {
            pending_include = true;
        } else if let Some(path) = flag.strip_prefix("-I") {
            if !path.is_empty() {
                dirs.push(PathBuf::from(path));
            }
        }
    }
    dirs
}

fn include_dirs(tsconfig_cflags: Option<&str>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(path) = env_path("TSDUCK_INCLUDE_DIR") {
        dirs.extend([path.clone(), path.join("tsduck"), path.join("tscore")]);
    }
    if let Some(prefix) = env_path("TSDUCK_PREFIX") {
        let include = prefix.join("include");
        dirs.extend([
            include.clone(),
            include.join("tsduck"),
            include.join("tscore"),
        ]);
    }
    if let Some(flags) = tsconfig_cflags {
        dirs.extend(parse_include_dirs(flags));
    }
    dirs.extend([
        PathBuf::from("/usr/include/tsduck"),
        PathBuf::from("/usr/include/tscore"),
        PathBuf::from("/usr/local/include/tsduck"),
        PathBuf::from("/usr/local/include/tscore"),
        PathBuf::from("/opt/tsduck/include/tsduck"),
        PathBuf::from("/opt/tsduck/include/tscore"),
    ]);

    let mut seen = HashSet::new();
    dirs.retain(|path| seen.insert(path.clone()));
    dirs
}

fn find_version_header(dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter().find_map(|dir| {
        let candidates = [dir.join("tsVersion.h"), dir.join("tscore/tsVersion.h")];
        candidates.into_iter().find(|path| path.is_file())
    })
}

fn parse_version_macro(source: &str, name: &str, path: &Path) -> u32 {
    for line in source.lines() {
        let mut words = line.split_whitespace();
        if words.next() == Some("#define") && words.next() == Some(name) {
            if let Some(value) = words.next() {
                return value.parse().unwrap_or_else(|error| {
                    panic!(
                        "TSDuck version macro {name} in {} is not an integer: {error}",
                        path.display()
                    )
                });
            }
        }
    }
    panic!(
        "TSDuck version header {} does not define {name}",
        path.display()
    );
}

fn tsduck_header_version(dirs: &[PathBuf]) -> TsduckHeaderVersion {
    let path = find_version_header(dirs).unwrap_or_else(|| {
        panic!(
            "TSDuck version header tsVersion.h was not found; set TSDUCK_PREFIX or TSDUCK_INCLUDE_DIR to a complete TSDuck 3.44 development installation"
        )
    });
    let source = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("unable to read {}: {error}", path.display()));
    let major = parse_version_macro(&source, "TS_VERSION_MAJOR", &path);
    let minor = parse_version_macro(&source, "TS_VERSION_MINOR", &path);
    if (major, minor) != (SUPPORTED_TSDUCK_MAJOR, SUPPORTED_TSDUCK_MINOR) {
        panic!(
            "unsupported TSDuck headers {major}.{minor} from {}; rustduck supports only {SUPPORTED_TSDUCK_MAJOR}.{SUPPORTED_TSDUCK_MINOR}.x. Select matching headers with TSDUCK_PREFIX/TSDUCK_INCLUDE_DIR and matching libraries with TSDUCK_LIBRARY_DIR",
            path.display()
        );
    }
    TsduckHeaderVersion { major, minor, path }
}

fn write_version_constants(version: &TsduckHeaderVersion) {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo must provide OUT_DIR"));
    let source = format!(
        "/// Major TSDuck version parsed from the native headers.\npub const TSDUCK_HEADER_VERSION_MAJOR: u32 = {};\n\n/// Minor TSDuck version parsed from the native headers.\npub const TSDUCK_HEADER_VERSION_MINOR: u32 = {};\n",
        version.major, version.minor
    );
    fs::write(out_dir.join("tsduck_version.rs"), source).unwrap_or_else(|error| {
        panic!(
            "unable to write version constants for {}: {error}",
            version.path.display()
        )
    });
}

fn configure_native_build(build: &mut cc::Build, dirs: &[PathBuf], flags: Option<&str>) {
    for dir in dirs {
        if dir.is_dir() {
            build.include(dir);
        }
    }
    if let Some(flags) = flags {
        for flag in flags.split_whitespace() {
            if let Some(define) = flag.strip_prefix("-D") {
                if !define.is_empty() {
                    build.define(define, None::<&str>);
                }
            } else if flag.starts_with("-std=") {
                build.flag(flag);
            }
        }
    }
}

fn generate_compile_commands(manifest_dir: &Path, compiler: &cc::Tool) -> std::io::Result<()> {
    let mut common_arguments = vec![compiler.path().to_string_lossy().into_owned()];
    common_arguments.extend(
        compiler
            .args()
            .iter()
            .map(|argument| argument.to_string_lossy().into_owned()),
    );
    let directory = manifest_dir.to_string_lossy().into_owned();
    let commands = NATIVE_SOURCES
        .iter()
        .map(|source| {
            let source_path = manifest_dir.join(source);
            let mut arguments = common_arguments.clone();
            arguments.extend([
                "-fsyntax-only".to_owned(),
                source_path.to_string_lossy().into_owned(),
            ]);
            serde_json::json!({
                "directory": directory,
                "arguments": arguments,
                "file": source_path.to_string_lossy(),
            })
        })
        .collect::<Vec<_>>();
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo must provide OUT_DIR"));
    fs::write(
        out_dir.join("compile_commands.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(&commands).expect("serialize compile commands")
        ),
    )
}

fn validate_native_manifest(manifest_dir: &Path) {
    let native_dir = manifest_dir.join("native");
    let mut discovered_sources = Vec::new();
    let mut discovered_headers = Vec::new();
    collect_native_files(
        &native_dir,
        &mut discovered_sources,
        &mut discovered_headers,
    )
    .unwrap_or_else(|error| panic!("unable to inspect {}: {error}", native_dir.display()));

    for (kind, discovered, manifest) in [
        ("source", discovered_sources, NATIVE_SOURCES.to_vec()),
        ("header", discovered_headers, NATIVE_HEADERS.to_vec()),
    ] {
        let discovered = discovered
            .iter()
            .map(|path| {
                path.strip_prefix(manifest_dir)
                    .expect("native file is beneath manifest dir")
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect::<HashSet<_>>();
        let manifest = manifest
            .into_iter()
            .map(str::to_owned)
            .collect::<HashSet<_>>();
        if discovered != manifest {
            panic!(
                "native {kind} manifest mismatch; discovered {discovered:?}, manifest {manifest:?}"
            );
        }
    }
}

fn collect_native_files(
    directory: &Path,
    sources: &mut Vec<PathBuf>,
    headers: &mut Vec<PathBuf>,
) -> std::io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_native_files(&path, sources, headers)?;
        } else if path.extension().is_some_and(|extension| extension == "cpp") {
            sources.push(path);
        } else if path.extension().is_some_and(|extension| extension == "h") {
            headers.push(path);
        }
    }
    Ok(())
}

fn emit_library_dir(variable: &str, path: &Path) {
    println!("{}", build_support::link_search(path));
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        let directive =
            build_support::checked_rpath(variable, path).unwrap_or_else(|error| panic!("{error}"));
        println!("{directive}");
    }
}

fn link_tsduck(use_tsconfig: bool) {
    if let Some(path) = env_path("TSDUCK_LIBRARY_DIR") {
        emit_library_dir("TSDUCK_LIBRARY_DIR", &path);
    } else if let Some(prefix) = env_path("TSDUCK_PREFIX") {
        for candidate in [prefix.join("lib"), prefix.join("lib64")] {
            if candidate.is_dir() {
                emit_library_dir("TSDUCK_PREFIX", &candidate);
            }
        }
    } else if use_tsconfig {
        if let Some(path) = command_stdout("tsconfig", &["--lib"]) {
            let path =
                build_support::validate_path("tsconfig --lib", std::ffi::OsStr::new(path.as_str()))
                    .unwrap_or_else(|error| panic!("{error}"));
            if path.is_dir() {
                emit_library_dir("tsconfig --lib", &path);
            }
        }
    }
    if use_tsconfig {
        if let Some(flags) = command_stdout("tsconfig", &["--libs"]) {
            for flag in flags.split_whitespace() {
                if let Some(library) = flag.strip_prefix("-l") {
                    if !library.is_empty() {
                        build_support::validate_flag("tsconfig --libs -l", library)
                            .unwrap_or_else(|error| panic!("{error}"));
                        println!("cargo:rustc-link-lib=dylib={library}");
                    }
                } else if let Some(path) = flag.strip_prefix("-L") {
                    if !path.is_empty() {
                        let path = build_support::validate_path(
                            "tsconfig --libs -L",
                            std::ffi::OsStr::new(path),
                        )
                        .unwrap_or_else(|error| panic!("{error}"));
                        println!("{}", build_support::link_search(&path));
                    }
                } else if flag == "-pthread" {
                    println!("cargo:rustc-link-arg=-pthread");
                }
            }
            return;
        }
    }
    println!("cargo:rustc-link-lib=dylib=tsduck");
    println!("cargo:rustc-link-lib=dylib=tscore");
}

fn main() {
    let manifest_dir = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").expect("Cargo must provide CARGO_MANIFEST_DIR"),
    );
    validate_native_manifest(&manifest_dir);
    println!("cargo:rerun-if-env-changed=DOCS_RS");
    if env::var_os("DOCS_RS").is_some() {
        write_version_constants(&TsduckHeaderVersion {
            major: SUPPORTED_TSDUCK_MAJOR,
            minor: SUPPORTED_TSDUCK_MINOR,
            path: PathBuf::from("docs.rs"),
        });
        return;
    }

    let use_tsconfig = !has_explicit_tsduck_env();
    let tsconfig_cflags = use_tsconfig
        .then(|| command_stdout("tsconfig", &["--cflags"]))
        .flatten();
    let include_dirs = include_dirs(tsconfig_cflags.as_deref());
    let version = tsduck_header_version(&include_dirs);
    write_version_constants(&version);

    let mut native = cxx_build::bridge("src/bridge.rs");
    native
        .warnings(true)
        .flag_if_supported("-std=c++20")
        .flag_if_supported("/std:c++20");
    for source in NATIVE_SOURCES {
        native.file(source);
    }
    configure_native_build(&mut native, &include_dirs, tsconfig_cflags.as_deref());
    if env::var_os("CARGO_FEATURE_NATIVE_TEST_HOOKS").is_some() {
        native.define("RUSTDUCK_NATIVE_TEST_HOOKS", "1");
    }
    if let Err(error) = generate_compile_commands(&manifest_dir, &native.get_compiler()) {
        println!("cargo:warning=unable to generate compile_commands.json: {error}");
    }
    native.compile("rustduck_bridge");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build_support.rs");
    println!("cargo:rerun-if-changed=src/bridge.rs");
    println!("cargo:rerun-if-changed={}", version.path.display());
    for source in NATIVE_SOURCES {
        println!("cargo:rerun-if-changed={source}");
    }
    for header in NATIVE_HEADERS {
        println!("cargo:rerun-if-changed={header}");
    }
    for name in [
        "TSDUCK_PREFIX",
        "TSDUCK_INCLUDE_DIR",
        "TSDUCK_LIBRARY_DIR",
        "PATH",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    link_tsduck(use_tsconfig);
}
