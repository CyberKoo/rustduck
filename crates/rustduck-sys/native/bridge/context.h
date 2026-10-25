#ifndef RUSTDUCK_BRIDGE_CONTEXT_H
#define RUSTDUCK_BRIDGE_CONTEXT_H

#include "rustduck-sys/native/bridge/common.h"

#include <memory>

namespace ts {
class DuckContext;
}

class RustDuckReport;

class RustDuckDuckContext final {
public:
  explicit RustDuckDuckContext(std::shared_ptr<void> context) noexcept;
  ~RustDuckDuckContext() noexcept;

  RustDuckDuckContext(const RustDuckDuckContext &) = delete;
  RustDuckDuckContext &operator=(const RustDuckDuckContext &) = delete;

  void *raw() const noexcept;
  std::shared_ptr<void> retain() const noexcept;
  ts::DuckContext &native() const;

private:
  std::shared_ptr<void> context_;
};

std::unique_ptr<RustDuckDuckContext>
rustduck_context_new(const RustDuckReport &report);
bool rustduck_context_set_default_charset(
    RustDuckDuckContext &context, rust::Slice<const std::uint8_t> charset);
void rustduck_context_set_default_cas_id(RustDuckDuckContext &context,
                                         std::uint16_t cas_id);
void rustduck_context_set_default_pds(RustDuckDuckContext &context,
                                      std::uint32_t pds);
void rustduck_context_add_standards(RustDuckDuckContext &context,
                                    std::uint32_t standards);
std::uint32_t rustduck_context_standards(const RustDuckDuckContext &context);
void rustduck_context_reset_standards(RustDuckDuckContext &context,
                                      std::uint32_t standards);
void rustduck_context_set_time_reference_offset(RustDuckDuckContext &context,
                                                std::int64_t offset_millis);
bool rustduck_context_set_time_reference(RustDuckDuckContext &context,
                                         rust::Slice<const std::uint8_t> name);

#endif
