use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub fn validate_path(variable: &str, value: &OsStr) -> Result<PathBuf, String> {
    let Some(text) = value.to_str() else {
        return Err(format!(
            "{variable} must be valid UTF-8; select a plain installation path"
        ));
    };
    if text.is_empty() {
        return Err(format!(
            "{variable} is empty; select a complete TSDuck installation"
        ));
    }
    if let Some(character) = text.chars().find(|character| character.is_control()) {
        return Err(format!(
            "{variable} contains control character U+{:04X}; cargo build directives are line-based, select a plain installation path",
            character as u32
        ));
    }
    Ok(PathBuf::from(text))
}

pub fn validate_flag(variable: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("{variable} produced an empty value"));
    }
    if let Some(character) = value.chars().find(|character| character.is_control()) {
        return Err(format!(
            "{variable} contains control character U+{:04X}; cargo build directives are line-based",
            character as u32
        ));
    }
    Ok(())
}

pub fn link_search(path: &Path) -> String {
    format!("cargo:rustc-link-search=native={}", path.display())
}

pub fn rpath(path: &Path) -> String {
    format!("cargo:rustc-link-arg=-Wl,-rpath,{}", path.display())
}

pub fn checked_rpath(variable: &str, path: &Path) -> Result<String, String> {
    let text = path.to_str().ok_or_else(|| {
        format!("{variable} must be valid UTF-8; select a plain installation path")
    })?;
    if text.contains(',') {
        return Err(format!(
            "{variable} contains a comma, which splits -Wl,-rpath linker arguments; select a comma-free installation path"
        ));
    }
    Ok(rpath(path))
}
