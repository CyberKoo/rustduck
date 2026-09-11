#include "rustduck-sys/native/bridge/system_monitor.h"

#include "rustduck-sys/native/tspy.h"
#include "rustduck-sys/native/bridge/test_hooks.h"

#include <memory>
#include <stdexcept>

RustDuckSystemMonitor::RustDuckSystemMonitor(void *monitor) noexcept : monitor_(monitor) {}

RustDuckSystemMonitor::~RustDuckSystemMonitor() noexcept {
  tspyDeleteSystemMonitor(monitor_);
}

void *RustDuckSystemMonitor::raw() const noexcept { return monitor_; }

std::unique_ptr<RustDuckSystemMonitor>
rustduck_system_monitor_new(const RustDuckReport &report,
                            rust::Slice<const std::uint8_t> config) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::MonitorConstruct);
  if (config.size() % sizeof(std::uint16_t) != 0) {
    throw std::invalid_argument("system monitor configuration is not UTF-16 aligned");
  }
  void *monitor = tspyNewSystemMonitor(report.raw(), rustduck::utf16_data(config), config.size());
  if (monitor == nullptr) {
    throw std::runtime_error("native system monitor construction failed");
  }
  return std::make_unique<RustDuckSystemMonitor>(monitor);
}

void rustduck_system_monitor_start(RustDuckSystemMonitor &monitor) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::MonitorStart);
  tspyStartSystemMonitor(monitor.raw());
}

void rustduck_system_monitor_stop(RustDuckSystemMonitor &monitor) {
  tspyStopSystemMonitor(monitor.raw());
}

void rustduck_system_monitor_wait(RustDuckSystemMonitor &monitor) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::MonitorWait);
  tspyWaitSystemMonitor(monitor.raw());
}
