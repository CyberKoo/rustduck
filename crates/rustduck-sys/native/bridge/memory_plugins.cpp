#include "rustduck-sys/native/bridge/memory_plugins.h"

#include "rustduck-sys/native/bridge/test_hooks.h"
#include "rustduck-sys/src/bridge.rs.h"

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <limits>
#include <optional>

#include <tsInputPlugin.h>
#include <tsOutputPlugin.h>
#include <tsPluginRepository.h>

namespace {

constexpr char kRustDuckMemoryPluginNameAscii[] = "rustduck-memory";
constexpr char16_t kRustDuckMemoryPluginName[] = u"rustduck-memory";
constexpr char16_t kCanonicalMemoryPluginName[] = u"memory";

std::optional<std::size_t> checked_packet_bytes(std::size_t packet_count) {
  if (packet_count > std::numeric_limits<std::size_t>::max() / ts::PKT_SIZE) {
    return std::nullopt;
  }
  return packet_count * ts::PKT_SIZE;
}

RustDuckMemoryCallbackResult
dispatch_memory_transfer(std::uint32_t event_code,
                         rust::Slice<const std::uint8_t> data,
                         std::size_t max_bytes, bool read_only,
                         std::uint8_t validity) {
  const rust::Slice<const std::uint8_t> plugin_name(
      reinterpret_cast<const std::uint8_t *>(kCanonicalMemoryPluginName),
      (sizeof(kCanonicalMemoryPluginName) / sizeof(char16_t) - 1) *
          sizeof(char16_t));
  return rustduck_memory_callback(event_code, plugin_name, data, max_bytes,
                                  read_only, validity);
}

// Shared base wiring `--event-code` for direct C++ memory plugins that bypass
// `ts::PluginEventHandlerRegistry::_mutex` across blocking queue waits.
template <typename BasePlugin> class RustDuckMemoryPluginBase : public BasePlugin {
public:
  RustDuckMemoryPluginBase(ts::TSP *tsp, const ts::UChar *description)
      : BasePlugin(tsp, description, u"[options]") {
    this->option(u"event-code", u'e', ts::Args::UINT32);
  }

  bool getOptions() override {
    this->getIntValue(event_code_, u"event-code", 0);
    return true;
  }

protected:
  std::uint32_t event_code_ = 0;
};

class RustDuckMemoryInputPlugin final
    : public RustDuckMemoryPluginBase<ts::InputPlugin> {
public:
  explicit RustDuckMemoryInputPlugin(ts::TSP *tsp)
      : RustDuckMemoryPluginBase(tsp,
                                 u"Receive packets from RustDuck memory queue") {
  }

  bool abortInput() override { return true; }

  std::size_t receive(ts::TSPacket *buffer, ts::TSPacketMetadata *,
                      std::size_t max_packets) override {
    try {
      if (buffer == nullptr || max_packets == 0) {
        return 0;
      }
      const auto max_bytes = checked_packet_bytes(max_packets);
      if (!max_bytes) {
        rustduck_memory_callback_writeback_failure(event_code_);
        return 0;
      }
      auto result = dispatch_memory_transfer(event_code_, {}, *max_bytes, false,
                                             0x07);
      if (!result.ok) {
        return 0;
      }
      if (result.data.size() > *max_bytes ||
          result.data.size() % ts::PKT_SIZE != 0) {
        rustduck_memory_callback_writeback_failure(event_code_);
        return 0;
      }
      rustduck_test_maybe_fail(RustDuckFailurePoint::MemoryWriteback);
      if (!result.data.empty()) {
        std::memcpy(buffer, result.data.data(), result.data.size());
      }
      return result.data.size() / ts::PKT_SIZE;
    } catch (...) {
      rustduck_memory_callback_writeback_failure(event_code_);
      return 0;
    }
  }
};

class RustDuckMemoryOutputPlugin final
    : public RustDuckMemoryPluginBase<ts::OutputPlugin> {
public:
  explicit RustDuckMemoryOutputPlugin(ts::TSP *tsp)
      : RustDuckMemoryPluginBase(tsp,
                                 u"Send packets to RustDuck memory queue") {}

  bool send(const ts::TSPacket *buffer, const ts::TSPacketMetadata *,
            std::size_t packet_count) override {
    try {
      if (packet_count == 0) {
        return true;
      }
      const auto bytes = checked_packet_bytes(packet_count);
      if (buffer == nullptr || !bytes) {
        rustduck_memory_callback_writeback_failure(event_code_);
        return false;
      }
      const rust::Slice<const std::uint8_t> data(
          reinterpret_cast<const std::uint8_t *>(buffer), *bytes);
      return dispatch_memory_transfer(event_code_, data, 0, true, 0x03).ok;
    } catch (...) {
      rustduck_memory_callback_writeback_failure(event_code_);
      return false;
    }
  }
};

ts::InputPlugin *create_input_plugin(ts::TSP *tsp) {
  return new RustDuckMemoryInputPlugin(tsp);
}

ts::OutputPlugin *create_output_plugin(ts::TSP *tsp) {
  return new RustDuckMemoryOutputPlugin(tsp);
}

// Register at static-initialization time (single-threaded, before `main`) so
// `ts::PluginRepository` maps stay immutable during runtime.
const ts::PluginRepository::Register kRegisterInput(kRustDuckMemoryPluginName,
                                                    &create_input_plugin);
const ts::PluginRepository::Register kRegisterOutput(kRustDuckMemoryPluginName,
                                                     &create_output_plugin);

} // namespace

rust::Str rustduck_memory_plugin_name() noexcept {
  return rust::Str(kRustDuckMemoryPluginNameAscii,
                   sizeof(kRustDuckMemoryPluginNameAscii) - 1);
}

void rustduck_memory_plugins_ensure_registered() noexcept {
  // Keep this translation unit and its static plugin registrations linked.
  (void)&kRegisterInput;
  (void)&kRegisterOutput;
}
