#ifndef RUSTDUCK_BRIDGE_INPUT_SWITCHER_H
#define RUSTDUCK_BRIDGE_INPUT_SWITCHER_H

#include "rustduck-sys/native/bridge/common.h"
#include "rustduck-sys/native/bridge/memory_handler.h"
#include "rustduck-sys/native/bridge/report.h"

#include <memory>
#include <vector>

struct RustDuckInputSwitcherConfig;

class RustDuckInputSwitcher final {
public:
  explicit RustDuckInputSwitcher(std::shared_ptr<void> switcher) noexcept;
  ~RustDuckInputSwitcher() noexcept;

  RustDuckInputSwitcher(const RustDuckInputSwitcher &) = delete;
  RustDuckInputSwitcher &operator=(const RustDuckInputSwitcher &) = delete;

  void *raw() const noexcept;
  void retain_handler(const RustDuckMemoryHandler &handler);
  void set_active(bool active) noexcept;

private:
  // Reverse member destruction joins/deletes the switcher before handlers.
  std::vector<std::shared_ptr<void>> handlers_;
  std::shared_ptr<void> switcher_;
  bool active_ = false;
};

std::unique_ptr<RustDuckInputSwitcher>
rustduck_input_switcher_new(const RustDuckReport &report);
void rustduck_input_switcher_register_input(
    RustDuckInputSwitcher &switcher, const RustDuckMemoryHandler &handler);
void rustduck_input_switcher_register_output(
    RustDuckInputSwitcher &switcher, const RustDuckMemoryHandler &handler);
void rustduck_input_switcher_prepare_memory();
bool rustduck_input_switcher_start(RustDuckInputSwitcher &switcher,
                                   const RustDuckInputSwitcherConfig &config);
void rustduck_input_switcher_stop(RustDuckInputSwitcher &switcher);
void rustduck_input_switcher_wait(RustDuckInputSwitcher &switcher);

#endif
