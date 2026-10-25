#ifndef RUSTDUCK_BRIDGE_SYSTEM_MONITOR_H
#define RUSTDUCK_BRIDGE_SYSTEM_MONITOR_H

#include "rustduck-sys/native/bridge/common.h"
#include "rustduck-sys/native/bridge/report.h"

#include <memory>

class RustDuckSystemMonitor final {
public:
  explicit RustDuckSystemMonitor(std::shared_ptr<void> monitor) noexcept;
  ~RustDuckSystemMonitor() noexcept;

  RustDuckSystemMonitor(const RustDuckSystemMonitor &) = delete;
  RustDuckSystemMonitor &operator=(const RustDuckSystemMonitor &) = delete;

  void *raw() const noexcept;

private:
  std::shared_ptr<void> monitor_;
};

std::unique_ptr<RustDuckSystemMonitor>
rustduck_system_monitor_new(const RustDuckReport &report,
                            rust::Slice<const std::uint8_t> config);
void rustduck_system_monitor_start(RustDuckSystemMonitor &monitor);
void rustduck_system_monitor_stop(RustDuckSystemMonitor &monitor);
void rustduck_system_monitor_wait(RustDuckSystemMonitor &monitor);

#endif
