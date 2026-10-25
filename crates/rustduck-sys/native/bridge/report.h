#ifndef RUSTDUCK_BRIDGE_REPORT_H
#define RUSTDUCK_BRIDGE_REPORT_H

#include "rustduck-sys/native/bridge/common.h"

#include <memory>

struct RustDuckReportState;

class RustDuckReport final {
public:
  RustDuckReport(void *report, bool owned, bool asynchronous);
  ~RustDuckReport() noexcept;

  RustDuckReport(const RustDuckReport &) = delete;
  RustDuckReport &operator=(const RustDuckReport &) = delete;

  void *raw() const noexcept;
  std::shared_ptr<void> retain() const noexcept;
  void terminate() noexcept;

private:
  std::shared_ptr<RustDuckReportState> state_;
};

std::unique_ptr<RustDuckReport> rustduck_report_null();
std::unique_ptr<RustDuckReport> rustduck_report_stderr();
std::unique_ptr<RustDuckReport>
rustduck_report_asynchronous(int severity, bool synchronous_log, bool timed_log,
                             std::size_t log_message_count);
std::unique_ptr<RustDuckReport>
rustduck_report_asynchronous_with_forwarder(int severity, bool synchronous_log,
                                            std::size_t log_message_count);
void rustduck_report_set_max_severity(RustDuckReport &report, int severity);
void rustduck_report_log(const RustDuckReport &report, int severity,
                         rust::Slice<const std::uint8_t> message);
void rustduck_report_terminate(RustDuckReport &report);

#ifdef RUSTDUCK_NATIVE_TEST_HOOKS
void rustduck_test_throw_standard();
void rustduck_test_throw_unknown();
#endif

#endif
