#include "rustduck-sys/native/bridge/report.h"

#include "rustduck-sys/native/bridge/test_hooks.h"
#include "rustduck-sys/native/tspy.h"
#include "rustduck-sys/src/bridge.rs.h"

#include <cstdint>
#include <memory>
#include <stdexcept>

namespace {

std::unique_ptr<RustDuckReport> make_report(void *report, bool owned,
                                            bool asynchronous) {
  if (report == nullptr) {
    throw std::runtime_error("native report construction failed");
  }
  try {
    return std::make_unique<RustDuckReport>(report, owned, asynchronous);
  } catch (...) {
    if (asynchronous) {
      tspyTerminateAsyncReport(report);
    }
    if (owned) {
      tspyDeleteReport(report);
    }
    throw;
  }
}

void report_forward_callback(int severity, const std::uint8_t *message,
                             std::size_t size) noexcept {
  try {
    const bool message_valid = message != nullptr || size == 0;
    const rust::Slice<const std::uint8_t> message_slice(
        message, message_valid ? size : 0);
    rustduck_report_forward_callback(severity, message_slice, message_valid);
  } catch (...) {
  }
}

} // namespace

RustDuckReport::RustDuckReport(void *report, bool owned,
                               bool asynchronous) noexcept
    : report_(report), owned_(owned), asynchronous_(asynchronous),
      terminated_(false) {}

void *RustDuckReport::raw() const noexcept { return report_; }

void RustDuckReport::terminate() noexcept {
  if (asynchronous_ && !terminated_) {
    tspyTerminateAsyncReport(report_);
    terminated_ = true;
  }
}

RustDuckReport::~RustDuckReport() noexcept {
  terminate();
  if (owned_) {
    tspyDeleteReport(report_);
  }
}

std::unique_ptr<RustDuckReport> rustduck_report_null() {
  rustduck_test_maybe_fail(RustDuckFailurePoint::ReportConstruct);
  return make_report(tspyNullReport(), false, false);
}

std::unique_ptr<RustDuckReport> rustduck_report_stderr() {
  rustduck_test_maybe_fail(RustDuckFailurePoint::ReportConstruct);
  return make_report(tspyStdErrReport(), false, false);
}

std::unique_ptr<RustDuckReport>
rustduck_report_asynchronous(int severity, bool synchronous_log, bool timed_log,
                             std::size_t log_message_count) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::ReportConstruct);
  return make_report(tspyNewAsyncReport(severity, synchronous_log, timed_log,
                                        log_message_count),
                     true, true);
}

std::unique_ptr<RustDuckReport>
rustduck_report_asynchronous_with_forwarder(int severity, bool synchronous_log,
                                            std::size_t log_message_count) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::ReportConstruct);
  return make_report(tspyNewPyAsyncReport(report_forward_callback, severity,
                                          synchronous_log, log_message_count),
                     true, true);
}

void rustduck_report_set_max_severity(RustDuckReport &report, int severity) {
  tspySetMaxSeverity(report.raw(), severity);
}

void rustduck_report_log(const RustDuckReport &report, int severity,
                         rust::Slice<const std::uint8_t> message) {
  tspyLogReport(report.raw(), severity, rustduck::utf16_data(message),
                rustduck::utf16_size(message));
}

void rustduck_report_terminate(RustDuckReport &report) { report.terminate(); }

#ifdef RUSTDUCK_NATIVE_TEST_HOOKS
void rustduck_test_throw_standard() { throw std::runtime_error("test"); }

void rustduck_test_throw_unknown() { throw 1; }
#endif
