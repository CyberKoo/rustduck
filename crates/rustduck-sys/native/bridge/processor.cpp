#include "rustduck-sys/native/bridge/processor.h"

#include "rustduck-sys/native/bridge/memory_plugins.h"
#include "rustduck-sys/native/bridge/test_hooks.h"
#include "rustduck-sys/native/tspy.h"
#include "rustduck-sys/src/bridge.rs.h"

#include <condition_variable>
#include <exception>
#include <memory>
#include <mutex>
#include <stdexcept>
#include <thread>
#include <utility>

namespace {

enum class ProcessorPhase {
  Idle,
  Starting,
  Running,
  Stopping,
  Finished,
  Closed,
};

} // namespace

// Shared synchronization state coordinating owner lifecycle transitions,
// cross-thread abort requests, and the internal native waiter thread.
class ProcessorSharedState final {
public:
  explicit ProcessorSharedState(void *processor) noexcept
      : processor_(processor) {}

  void request_abort() {
    void *processor = nullptr;
    {
      std::unique_lock lock(mutex_);
      abort_requested_ = true;
      if (phase_ != ProcessorPhase::Running || abort_dispatched_ ||
          processor_ == nullptr) {
        return;
      }
      abort_dispatched_ = true;
      phase_ = ProcessorPhase::Stopping;
      ++requests_in_flight_;
      processor = processor_;
    }
    struct InFlightGuard {
      ProcessorSharedState *self;
      ~InFlightGuard() noexcept {
        std::unique_lock lock(self->mutex_);
        --self->requests_in_flight_;
        if (self->requests_in_flight_ == 0) {
          self->changed_.notify_all();
        }
      }
    } guard{this};
    tspyAbortTSProcessor(processor);
  }

  bool begin_start() noexcept {
    std::unique_lock lock(mutex_);
    if (phase_ != ProcessorPhase::Idle || abort_requested_) {
      if (phase_ == ProcessorPhase::Idle) {
        phase_ = ProcessorPhase::Finished;
      }
      return false;
    }
    phase_ = ProcessorPhase::Starting;
    return true;
  }

  void finish_start_failed() noexcept {
    std::unique_lock lock(mutex_);
    if (phase_ != ProcessorPhase::Closed) {
      phase_ = ProcessorPhase::Finished;
    }
    changed_.notify_all();
  }

  // Returns true when an abort was requested during `Starting`, so the owner
  // thread dispatches `tspyAbortTSProcessor` synchronously before spawning the
  // waiter thread.
  bool finish_start_succeeded() noexcept {
    std::unique_lock lock(mutex_);
    if (abort_requested_) {
      abort_dispatched_ = true;
      phase_ = ProcessorPhase::Stopping;
      return true;
    }
    phase_ = ProcessorPhase::Running;
    return false;
  }

  void mark_finished(std::exception_ptr exception) noexcept {
    std::unique_lock lock(mutex_);
    if (phase_ != ProcessorPhase::Closed) {
      phase_ = ProcessorPhase::Finished;
    }
    if (!wait_exception_) {
      wait_exception_ = exception;
    }
    changed_.notify_all();
  }

  void drain_and_finish() noexcept {
    std::unique_lock lock(mutex_);
    if (phase_ != ProcessorPhase::Closed) {
      phase_ = ProcessorPhase::Finished;
    }
    changed_.wait(lock, [this] { return requests_in_flight_ == 0; });
  }

  std::exception_ptr take_wait_exception() noexcept {
    std::unique_lock lock(mutex_);
    std::exception_ptr exception = wait_exception_;
    wait_exception_ = nullptr;
    return exception;
  }

  bool is_started() const noexcept {
    std::unique_lock lock(mutex_);
    return phase_ == ProcessorPhase::Starting ||
           phase_ == ProcessorPhase::Running ||
           phase_ == ProcessorPhase::Stopping;
  }

  void close() noexcept {
    std::unique_lock lock(mutex_);
    phase_ = ProcessorPhase::Closed;
    processor_ = nullptr;
    changed_.wait(lock, [this] { return requests_in_flight_ == 0; });
  }

private:
  mutable std::mutex mutex_;
  std::condition_variable changed_;
  void *processor_;
  std::size_t requests_in_flight_ = 0;
  ProcessorPhase phase_ = ProcessorPhase::Idle;
  bool abort_requested_ = false;
  bool abort_dispatched_ = false;
  std::exception_ptr wait_exception_;
};

// Request-only cross-thread abort handle exposing no owner lifecycle actions.
class RustDuckProcessorAbortToken final {
public:
  explicit RustDuckProcessorAbortToken(
      std::shared_ptr<ProcessorSharedState> state) noexcept
      : state_(std::move(state)) {}

  void request() const { state_->request_abort(); }

private:
  std::shared_ptr<ProcessorSharedState> state_;
};

RustDuckTSProcessor::RustDuckTSProcessor(std::shared_ptr<void> processor)
    : processor_(std::move(processor)),
      state_(std::make_shared<ProcessorSharedState>(processor_.get())),
      abort_token_(std::make_shared<RustDuckProcessorAbortToken>(state_)) {}

RustDuckTSProcessor::~RustDuckTSProcessor() noexcept {
  try {
    state_->request_abort();
  } catch (...) {
  }
  state_->close();
  if (waiter_.joinable()) {
    waiter_.join();
  }
}

void *RustDuckTSProcessor::raw() const noexcept { return processor_.get(); }

void RustDuckTSProcessor::retain_handler(const RustDuckMemoryHandler &handler) {
  handlers_.push_back(handler.retain());
}

const std::shared_ptr<RustDuckProcessorAbortToken> &
RustDuckTSProcessor::abort_token() const noexcept {
  return abort_token_;
}

void RustDuckTSProcessor::abort_and_wait_synchronously() noexcept {
  try {
    state_->request_abort();
  } catch (...) {
  }
  state_->drain_and_finish();
  try {
    tspyWaitTSProcessor(processor_.get());
  } catch (...) {
  }
}

bool RustDuckTSProcessor::start(const tspyTSProcessorArgs &args) {
  if (!state_->begin_start()) {
    return false;
  }
  bool started = false;
  try {
    started = tspyStartTSProcessor(processor_.get(), &args);
  } catch (...) {
    state_->finish_start_failed();
    throw;
  }
  if (!started) {
    state_->finish_start_failed();
    return false;
  }

  try {
    if (state_->finish_start_succeeded()) {
      tspyAbortTSProcessor(processor_.get());
    }
    auto state = state_;
    void *raw_processor = processor_.get();
    waiter_ = std::thread([state = std::move(state), raw_processor]() {
      std::exception_ptr exception;
      try {
        tspyWaitTSProcessor(raw_processor);
      } catch (...) {
        exception = std::current_exception();
      }
      state->mark_finished(exception);
    });
  } catch (...) {
    abort_and_wait_synchronously();
    throw;
  }
  return true;
}

void RustDuckTSProcessor::wait() {
  if (waiter_.joinable()) {
    waiter_.join();
  }
  if (auto exception = state_->take_wait_exception()) {
    std::rethrow_exception(exception);
  }
}

bool RustDuckTSProcessor::is_started() const noexcept {
  return state_->is_started();
}

std::unique_ptr<RustDuckTSProcessor>
rustduck_processor_new(const RustDuckReport &report) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::ProcessorConstruct);
  auto processor =
      std::shared_ptr<void>(tspyNewTSProcessor(report.raw()),
                            [report = report.retain()](void *pointer) {
                              if (pointer != nullptr) {
                                tspyDeleteTSProcessor(pointer);
                              }
                            });
  if (!processor) {
    throw std::runtime_error("native processor construction failed");
  }
  return std::make_unique<RustDuckTSProcessor>(std::move(processor));
}

void rustduck_processor_register_input(RustDuckTSProcessor &processor,
                                       const RustDuckMemoryHandler &handler) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::ProcessorRegisterHandler);
  processor.retain_handler(handler);
  tspyPluginEventHandlerRegisterInput(processor.raw(), handler.raw());
}

void rustduck_processor_register_output(RustDuckTSProcessor &processor,
                                        const RustDuckMemoryHandler &handler) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::ProcessorRegisterHandler);
  processor.retain_handler(handler);
  tspyPluginEventHandlerRegisterOutput(processor.raw(), handler.raw());
}

void rustduck_processor_prepare_memory() {
  rustduck_test_maybe_fail(RustDuckFailurePoint::ProcessorRegisterHandler);
  rustduck_memory_plugins_ensure_registered();
}

bool rustduck_processor_start(RustDuckTSProcessor &processor,
                              const RustDuckProcessorConfig &config) {
  rustduck_test_maybe_fail(RustDuckFailurePoint::ProcessorStart);
  const rustduck::AlignedUtf16 plugins(config.plugins);
  constexpr const char *kRangeError =
      "processor numeric option is outside valid native range";
  const tspyTSProcessorArgs args{
      rustduck::checked_non_negative_long(config.ignore_joint_termination,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.buffer_size, kRangeError),
      rustduck::checked_non_negative_long(config.max_flushed_packets,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.max_input_packets,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.max_output_packets,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.initial_input_packets,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.add_input_stuffing_0,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.add_input_stuffing_1,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.add_start_stuffing,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.add_stop_stuffing,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.bitrate, kRangeError),
      rustduck::checked_non_negative_long(config.bitrate_adjust_interval,
                                          kRangeError),
      rustduck::checked_non_negative_long(config.receive_timeout, kRangeError),
      config.log_plugin_index ? 1L : 0L,
      plugins.mutable_data(),
      plugins.size(),
  };
  return processor.start(args);
}

void rustduck_processor_abort(RustDuckTSProcessor &processor) {
  processor.abort_token()->request();
}

void rustduck_processor_wait(RustDuckTSProcessor &processor) { processor.wait(); }

bool rustduck_processor_is_started(const RustDuckTSProcessor &processor) {
  return processor.is_started();
}

std::shared_ptr<RustDuckProcessorAbortToken>
rustduck_processor_abort_token(const RustDuckTSProcessor &processor) {
  return processor.abort_token();
}

void rustduck_processor_abort_token_request(
    const RustDuckProcessorAbortToken &token) {
  token.request();
}
