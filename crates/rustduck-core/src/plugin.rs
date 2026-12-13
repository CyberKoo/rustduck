//! Typed TSDuck plugin specifications and shared UTF-16 serialization.

use rustduck_sys::bridge::ffi;

use crate::{Error, Result};

const MULTISTRING_DELIMITER: char = '\u{ffff}';

pub(crate) fn validate_multistring_token(field: &'static str, value: &str) -> Result<()> {
    if value.contains(MULTISTRING_DELIMITER) {
        return Err(Error::InvalidArgument {
            field,
            message: "must not contain the U+FFFF multistring delimiter".to_owned(),
        });
    }
    Ok(())
}

fn is_plugin_section_switch(value: &str) -> bool {
    matches!(value, "-I" | "-P" | "-O")
}

/// One TSDuck plugin name and its command-line arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginOptions {
    name: String,
    arguments: Vec<String>,
}

impl PluginOptions {
    /// Creates one native plugin specification.
    pub fn new(
        name: impl Into<String>,
        arguments: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            name: name.into(),
            arguments: arguments.into_iter().map(Into::into).collect(),
        }
    }

    /// Creates one plugin without arguments.
    pub fn without_arguments(name: impl Into<String>) -> Self {
        Self::new(name, std::iter::empty::<String>())
    }

    pub(crate) fn memory(event_code: u32) -> Self {
        Self::new(
            ffi::rustduck_memory_plugin_name(),
            ["--event-code".to_owned(), event_code.to_string()],
        )
    }

    pub(crate) fn append_to(&self, values: &mut Vec<String>) {
        values.push(self.name.clone());
        values.extend(self.arguments.iter().cloned());
    }

    pub(crate) fn validate_native(&self, field: &'static str) -> Result<()> {
        validate_multistring_token(field, &self.name)?;
        if self.name.is_empty() || is_plugin_section_switch(&self.name) {
            return Err(Error::InvalidArgument {
                field,
                message: "must specify a valid native plugin name".to_owned(),
            });
        }
        if self.name.eq_ignore_ascii_case("memory")
            || self
                .name
                .eq_ignore_ascii_case(ffi::rustduck_memory_plugin_name())
        {
            return Err(Error::InvalidArgument {
                field,
                message: "use the typed memory endpoint variant for the memory plugin".to_owned(),
            });
        }
        for argument in &self.arguments {
            validate_multistring_token(field, argument)?;
            if is_plugin_section_switch(argument) {
                return Err(Error::InvalidArgument {
                    field,
                    message: "plugin arguments cannot switch plugin sections with -I, -P, or -O"
                        .to_owned(),
                });
            }
        }
        Ok(())
    }
}

/// An ordered processor-plugin chain.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginChain(Vec<PluginOptions>);

impl PluginChain {
    /// Creates an empty chain.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends one plugin.
    pub fn push(&mut self, plugin: PluginOptions) {
        self.0.push(plugin);
    }

    /// Iterates in configured order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &PluginOptions> {
        self.0.iter()
    }
}

impl From<Vec<PluginOptions>> for PluginChain {
    fn from(value: Vec<PluginOptions>) -> Self {
        Self(value)
    }
}

pub(crate) fn processor_plugins(
    application: &str,
    input: Option<&PluginOptions>,
    processors: &PluginChain,
    output: Option<&PluginOptions>,
) -> Vec<u8> {
    let mut values = vec![application.to_owned()];
    if let Some(input) = input {
        values.push("-I".to_owned());
        input.append_to(&mut values);
    }
    for plugin in processors.iter() {
        values.push("-P".to_owned());
        plugin.append_to(&mut values);
    }
    if let Some(output) = output {
        values.push("-O".to_owned());
        output.append_to(&mut values);
    }
    encode_multistring(&values)
}

pub(crate) fn encode_multistring(values: &[String]) -> Vec<u8> {
    let mut units = Vec::new();
    for (index, value) in values.iter().enumerate() {
        if index != 0 {
            units.push(0xffff);
        }
        units.push(0xfeff);
        units.extend(value.encode_utf16());
    }
    units.into_iter().flat_map(u16::to_ne_bytes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializer_preserves_plugin_order() {
        let bytes = processor_plugins(
            "rustduck",
            Some(&PluginOptions::new("file", ["input.ts"])),
            &PluginChain::from(vec![PluginOptions::new("filter", ["--service", "1"])]),
            Some(&PluginOptions::without_arguments("drop")),
        );
        let units = bytes
            .chunks_exact(2)
            .map(|bytes| u16::from_ne_bytes([bytes[0], bytes[1]]))
            .collect::<Vec<_>>();
        assert_eq!(units[0], 0xfeff);
        assert!(units.contains(&0xffff));
        assert!(units.iter().filter(|&&unit| unit == 0xfeff).count() > 1);
    }

    #[test]
    fn rejects_section_switches_and_multistring_delimiters() {
        for invalid in [
            PluginOptions::without_arguments(""),
            PluginOptions::without_arguments("-O"),
            PluginOptions::without_arguments("memory"),
            PluginOptions::without_arguments(ffi::rustduck_memory_plugin_name()),
            PluginOptions::without_arguments("null\u{ffff}-O"),
            PluginOptions::new("null", ["-O", "memory"]),
            PluginOptions::new("null", ["-I", "file"]),
            PluginOptions::new("null", ["-P", "filter"]),
            PluginOptions::new("null", ["ok", "bad\u{ffff}-O"]),
        ] {
            assert!(
                matches!(
                    invalid.validate_native("plugins"),
                    Err(Error::InvalidArgument { .. })
                ),
                "plugin {invalid:?} must be rejected"
            );
        }
        assert!(matches!(
            validate_multistring_token("application_name", "app\u{ffff}-I"),
            Err(Error::InvalidArgument { .. })
        ));
    }
}
