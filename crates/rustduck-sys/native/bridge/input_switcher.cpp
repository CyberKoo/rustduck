#include "rustduck-sys/native/bridge/input_switcher.h"

#include "rustduck-sys/native/bridge/memory_plugins.h"
#include "rustduck-sys/native/bridge/test_hooks.h"
#include "rustduck-sys/native/tspy.h"
#include "rustduck-sys/src/bridge.rs.h"

#include <cstdint>
#include <limits>
#include <memory>
#include <stdexcept>
#include <utility>

RustDuckInputSwitcher::RustDuckInputSwitcher(
    std::shared_ptr<void> switcher) noexcept
    : switcher_(std::move(switcher)) {}

RustDuckInputSwitcher::~RustDuckInputSwitcher() noexcept {
  if (active_) {
    try {
      tspyStopInputSwitcher(switcher_.get());
    } catch (...) {
    }
    try {
      tspyWaitInputSwitcher(switcher_.get());
    } catch (...) {
    }
    active_ = false;
  }
}

void *RustDuckInputSwitcher::raw() const noexcept { return switcher_.get(); }

void RustDuckInputSwitcher::retain_handler(
    const RustDuckMemoryHandler &handler) {
  handlers_.push_back(handler.retain());
}

void RustDuckInputSwitcher::set_active(bool active) noexcept {
  active_ = active;
}

std::unique_ptr<RustDuckInputSwitcher>
rustduck_input_switcher_new(const RustDuckReport &report) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::SwitcherConstruct);
  auto switcher =
      std::shared_ptr<void>(tspyNewInputSwitcher(report.raw()),
                            [report = report.retain()](void *pointer) {
                              if (pointer != nullptr) {
                                tspyDeleteInputSwitcher(pointer);
                              }
                            });
  if (!switcher) {
    throw std::runtime_error("native input switcher construction failed");
  }
  return std::make_unique<RustDuckInputSwitcher>(std::move(switcher));
}

void rustduck_input_switcher_register_input(
    RustDuckInputSwitcher &switcher, const RustDuckMemoryHandler &handler) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::SwitcherRegisterHandler);
  switcher.retain_handler(handler);
  tspyPluginEventHandlerRegisterInput(switcher.raw(), handler.raw());
}

void rustduck_input_switcher_register_output(
    RustDuckInputSwitcher &switcher, const RustDuckMemoryHandler &handler) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::SwitcherRegisterHandler);
  switcher.retain_handler(handler);
  tspyPluginEventHandlerRegisterOutput(switcher.raw(), handler.raw());
}

void rustduck_input_switcher_prepare_memory() {
  rustduck_test_maybe_fail(RustDuckFailurePoint::SwitcherRegisterHandler);
  rustduck_memory_plugins_ensure_registered();
}

bool rustduck_input_switcher_start(RustDuckInputSwitcher &switcher,
                                   const RustDuckInputSwitcherConfig &config) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::SwitcherStart);
  const rustduck::AlignedUtf16 plugins(config.plugins);
  const rustduck::AlignedUtf16 event_command(config.event_command);
  const rustduck::AlignedUtf16 event_udp_address(config.event_udp_address);
  const rustduck::AlignedUtf16 event_local_address(config.event_local_address);
  constexpr const char *kRangeError =
      "input switcher numeric option is outside valid native range";
  const tspyInputSwitcherArgs args{
      config.fast_switch ? 1L : 0L,
      config.delayed_switch ? 1L : 0L,
      config.terminate ? 1L : 0L,
      config.reuse_port ? 1L : 0L,
      rustduck::checked_non_negative_long(config.first_input, kRangeError),
      rustduck::checked_bounded_long(
          config.primary_input, -1, std::numeric_limits<long>::max(),
          kRangeError),
      rustduck::checked_non_negative_long(config.cycle_count, kRangeError),
      rustduck::checked_non_negative_long(config.buffered_packets, kRangeError),
      rustduck::checked_non_negative_long(config.max_input_packets,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.max_output_packets,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.sock_buffer, kRangeError),
      rustduck::checked_bounded_long(config.remote_server_port, 0, 65535,
                                     kRangeError),
      rustduck::checked_non_negative_long(config.receive_timeout, kRangeError),
      plugins.mutable_data(),
      plugins.size(),
      event_command.mutable_data(),
      event_command.size(),
      event_udp_address.mutable_data(),
      event_udp_address.size(),
      rustduck::checked_bounded_long(config.event_udp_port, 0, 65535,
                                     kRangeError),
      event_local_address.mutable_data(),
      event_local_address.size(),
      rustduck::checked_bounded_long(config.event_ttl, 0, 255, kRangeError),
  };
  const bool started = tspyStartInputSwitcher(switcher.raw(), &args);
  if (started) {
    switcher.set_active(true);
  }
  return started;
}

void rustduck_input_switcher_stop(RustDuckInputSwitcher &switcher) {
  tspyStopInputSwitcher(switcher.raw());
}

void rustduck_input_switcher_wait(RustDuckInputSwitcher &switcher) {
  tspyWaitInputSwitcher(switcher.raw());
  switcher.set_active(false);
}
