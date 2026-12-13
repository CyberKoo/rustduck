#ifndef RUSTDUCK_BRIDGE_MEMORY_PLUGINS_H
#define RUSTDUCK_BRIDGE_MEMORY_PLUGINS_H

#include "rust/cxx.h"

// Returns the private TSDuck plugin name registered for RustDuck memory
// endpoints.
rust::Str rustduck_memory_plugin_name() noexcept;

// Ensures the private lock-free RustDuck memory input/output plugins are
// linked and registered in `ts::PluginRepository`.
void rustduck_memory_plugins_ensure_registered() noexcept;

#endif
