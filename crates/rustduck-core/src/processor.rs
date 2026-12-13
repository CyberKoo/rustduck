//! Typed, single-threaded `TSProcessor` lifecycle management.

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use rustduck_sys::bridge::ffi;

use crate::error::native_exception;
use crate::host::{invalid_state, require_state};
use crate::memory::{MemoryInputBinding, MemoryOutputBinding, install_dispatcher};
use crate::{CallbackError, Error, HostState, MemoryInput, MemoryOutput, Report, Result};

mod config;
mod native_config;

pub use config::{ProcessorConfig, ProcessorInput, ProcessorOutput};

/// Result of an owner-thread non-blocking termination check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WaitStatus {
    /// Native processing is still active.
    Pending,
    /// Native processing has terminated.
    Stopped,
}

/// A cloneable, thread-safe request-only processor stop token.
///
/// `request` may be called from any thread before [`TSProcessor::start`],
/// while the owner is in [`TSProcessor::start`], or while processing is
/// active. Early requests are sticky so cancellation is preserved through
/// startup. It neither waits for termination nor exposes a native owner; the
/// thread holding [`TSProcessor`] must still wait before it drops that owner.
/// Requests after native completion or deletion are no-ops.
#[derive(Clone)]
pub struct AbortToken {
    native: cxx::SharedPtr<ffi::RustDuckProcessorAbortToken>,
    endpoints: Arc<Mutex<AbortEndpointState>>,
}

struct AbortEndpointState {
    aborted: bool,
    endpoints: Option<AbortEndpoints>,
}

struct AbortEndpoints {
    input: Option<Arc<MemoryInput>>,
    output: Option<Arc<MemoryOutput>>,
}

// SAFETY: the token's C++ implementation coordinates lifecycle phase
// transitions under its mutex, defers native abort during startup until
// `tspyStartTSProcessor` finishes, dispatches `tspyAbortTSProcessor` at most
// once while running, drains in-flight requests before native deletion, and
// turns post-finish/post-close requests into no-ops. It exposes no owner,
// wait, or delete operation to the receiving thread. Rust endpoint access is
// synchronized by its own mutex, and both endpoint types are Send + Sync.
unsafe impl Send for AbortToken {}

// SAFETY: `request` is the public operation and the C++ token protects its full
// state with a mutex. The Rust endpoint state also uses a mutex, so concurrent
// immutable Rust references are safe.
unsafe impl Sync for AbortToken {}

impl AbortToken {
    /// Requests native processing termination without waiting for it.
    ///
    /// This is idempotent and sticky: a request made before or during
    /// [`TSProcessor::start`] prevents or immediately terminates processing,
    /// while a request made after completion or deletion is ignored. Bound
    /// memory queues are aborted before the native request, waking blocked
    /// callbacks and callers.
    pub fn request(&self) {
        {
            // Lock order is endpoint attachment, then queue. Owner cleanup
            // detaches under this same lock, draining access to its endpoints.
            // Release this guard before calling native code.
            let mut state = self
                .endpoints
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            state.aborted = true;
            if let Some(endpoints) = state.endpoints.as_ref() {
                if let Some(input) = &endpoints.input {
                    input.abort();
                }
                if let Some(output) = &endpoints.output {
                    output.abort();
                }
            }
        }
        if let Some(token) = self.native.as_ref() {
            // The C++ token contains native exceptions and a closed token is a
            // documented no-op. This request-only API intentionally has no
            // caller-actionable failure mode.
            let _ = ffi::rustduck_processor_abort_token_request(token);
        }
    }

    fn detach_endpoints(&self) {
        self.endpoints
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .endpoints
            .take();
    }
}

/// A `!Send + !Sync` TSDuck processor owner.
///
/// `native` is declared before the report and endpoint leases. Therefore the
/// native processor is deleted before any object it can borrow. `Drop` aborts
/// and waits for active work before that deletion.
pub struct TSProcessor {
    native: cxx::UniquePtr<ffi::RustDuckTSProcessor>,
    report: Rc<Report>,
    input_binding: Option<MemoryInputBinding>,
    output_binding: Option<MemoryOutputBinding>,
    input: Option<Arc<MemoryInput>>,
    output: Option<Arc<MemoryOutput>>,
    abort_token: AbortToken,
    native_shutdown_required: bool,
    state: HostState,
}

impl TSProcessor {
    /// Creates a processor bound to `report`.
    pub fn new(report: Rc<Report>) -> Result<Self> {
        let native = ffi::rustduck_processor_new(report.native())
            .map_err(|error| native_exception("TSProcessor::new", error))?;
        let Some(native_ref) = native.as_ref() else {
            return Err(Error::NativeFailure {
                operation: "TSProcessor::new",
            });
        };
        let abort_token = AbortToken {
            native: ffi::rustduck_processor_abort_token(native_ref),
            endpoints: Arc::new(Mutex::new(AbortEndpointState {
                aborted: false,
                endpoints: None,
            })),
        };
        Ok(Self {
            native,
            report,
            input_binding: None,
            output_binding: None,
            input: None,
            output: None,
            abort_token,
            native_shutdown_required: false,
            state: HostState::Created,
        })
    }

    /// Returns the report retained for the processor's native lifetime.
    pub fn report(&self) -> &Rc<Report> {
        &self.report
    }

    /// Returns the observable host lifecycle state.
    pub const fn state(&self) -> HostState {
        self.state
    }

    /// Returns a cloneable token that can request termination from any thread.
    ///
    /// The token is request-only: native waiting and destruction remain on the
    /// thread that owns this processor.
    pub fn abort_token(&self) -> AbortToken {
        self.abort_token.clone()
    }

    /// Starts native processing with typed plugins and optional memory endpoints.
    pub fn start(&mut self, config: &ProcessorConfig) -> Result<()> {
        require_state("TSProcessor", "start", self.state, HostState::Created)?;
        config::validate(config)?;

        let input = config::memory_input(config);
        let output = config::memory_output(config);
        if input.is_some() || output.is_some() {
            install_dispatcher()?;
        }

        let input_binding = input.as_ref().map(|endpoint| endpoint.bind()).transpose()?;
        let output_binding = output
            .as_ref()
            .map(|endpoint| endpoint.bind())
            .transpose()?;
        let native_config =
            native_config::build(config, input_binding.as_ref(), output_binding.as_ref())?;

        // From here registrations can have modified native state. Store all
        // dependencies before calling native code; any subsequent failure is
        // terminal and releases the leases only after native deletion in Drop.
        self.input_binding = input_binding;
        self.output_binding = output_binding;
        self.input = input;
        self.output = output;
        let already_aborted = {
            let mut state = self
                .abort_token
                .endpoints
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            if state.aborted {
                true
            } else {
                state.endpoints = Some(AbortEndpoints {
                    input: self.input.as_ref().map(Arc::clone),
                    output: self.output.as_ref().map(Arc::clone),
                });
                false
            }
        };
        if already_aborted {
            self.fail_memory_endpoints();
            self.state = HostState::Failed;
            return Err(Error::NativeFailure {
                operation: "TSProcessor::start",
            });
        }

        self.native_shutdown_required = true;
        if let Err(error) = self.register_memory_handlers() {
            self.abort_token.detach_endpoints();
            self.fail_memory_endpoints();
            self.state = HostState::Failed;
            return Err(error);
        }

        let started = ffi::rustduck_processor_start(self.native.pin_mut(), &native_config)
            .map_err(|error| self.fail_after_native_exception("TSProcessor::start", error))?;
        if !started {
            self.abort_token.detach_endpoints();
            self.fail_memory_endpoints();
            self.state = HostState::Failed;
            return Err(Error::NativeFailure {
                operation: "TSProcessor::start",
            });
        }
        self.state = HostState::Running;
        Ok(())
    }

    /// Requests processor abort. The host remains owned by this thread.
    pub fn abort(&mut self) -> Result<()> {
        require_state("TSProcessor", "abort", self.state, HostState::Running)?;
        self.fail_memory_endpoints();
        self.state = HostState::Stopping;
        ffi::rustduck_processor_abort(self.native.pin_mut())
            .map_err(|error| self.fail_after_native_exception("TSProcessor::abort", error))
    }

    /// Performs a non-blocking owner-thread termination check.
    ///
    /// Native termination is observed through the processor's internal native
    /// waiter thread. When that waiter has completed, this method joins it
    /// immediately and performs the same cleanup transition as
    /// [`Self::wait_for_termination`], returning [`WaitStatus::Stopped`].
    pub fn try_wait(&mut self) -> Result<WaitStatus> {
        if !self.state.is_active() {
            return Err(invalid_state("TSProcessor", "try_wait", self.state));
        }
        let started = ffi::rustduck_processor_is_started(
            self.native
                .as_ref()
                .expect("TSProcessor construction rejects null owners"),
        )
        .map_err(|error| self.fail_after_native_exception("TSProcessor::try_wait", error))?;
        if started {
            Ok(WaitStatus::Pending)
        } else {
            // The internal native waiter has finished; join it immediately so
            // any native wait exception and cleanup transition match blocking
            // `wait_for_termination`.
            ffi::rustduck_processor_wait(self.native.pin_mut()).map_err(|error| {
                self.fail_after_native_exception("TSProcessor::try_wait", error)
            })?;
            self.finish_wait();
            Ok(WaitStatus::Stopped)
        }
    }

    /// Waits for native processing to terminate.
    pub fn wait_for_termination(&mut self) -> Result<()> {
        if !self.state.is_active() {
            return Err(invalid_state(
                "TSProcessor",
                "wait_for_termination",
                self.state,
            ));
        }
        ffi::rustduck_processor_wait(self.native.pin_mut()).map_err(|error| {
            self.fail_after_native_exception("TSProcessor::wait_for_termination", error)
        })?;
        self.finish_wait();
        Ok(())
    }

    /// Takes the latest structured error produced by a bound memory endpoint.
    pub fn take_memory_error(&self) -> Option<CallbackError> {
        self.input
            .as_ref()
            .and_then(|endpoint| endpoint.take_callback_error())
            .or_else(|| {
                self.output
                    .as_ref()
                    .and_then(|endpoint| endpoint.take_callback_error())
            })
    }

    fn finish_wait(&mut self) {
        self.abort_token.detach_endpoints();
        self.close_memory_endpoints();
        self.native_shutdown_required = false;
        self.state = HostState::Stopped;
    }

    fn register_memory_handlers(&mut self) -> Result<()> {
        if self.input_binding.is_some() {
            ffi::rustduck_processor_prepare_memory()
                .map_err(|error| native_exception("TSProcessor::register_input", error))?;
        }
        if self.output_binding.is_some() {
            ffi::rustduck_processor_prepare_memory()
                .map_err(|error| native_exception("TSProcessor::register_output", error))?;
        }
        Ok(())
    }

    fn fail_after_native_exception(
        &mut self,
        operation: &'static str,
        error: cxx::Exception,
    ) -> Error {
        self.abort_token.detach_endpoints();
        self.fail_memory_endpoints();
        self.state = HostState::Failed;
        native_exception(operation, error)
    }

    fn fail_memory_endpoints(&self) {
        if let Some(endpoint) = &self.input {
            endpoint.abort();
        }
        if let Some(endpoint) = &self.output {
            endpoint.abort();
        }
    }

    fn close_memory_endpoints(&self) {
        if let Some(endpoint) = &self.input {
            endpoint.close();
        }
        if let Some(endpoint) = &self.output {
            endpoint.close();
        }
    }
}

impl Drop for TSProcessor {
    fn drop(&mut self) {
        self.abort_token.detach_endpoints();
        if self.native_shutdown_required {
            self.fail_memory_endpoints();
            let _ = ffi::rustduck_processor_abort(self.native.pin_mut());
            let _ = ffi::rustduck_processor_wait(self.native.pin_mut());
        }
        // `native` drops first by field order. Its deletion precedes handler
        // destruction and release of endpoint bindings.
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::*;
    use crate::{MemoryQueuePolicy, PluginOptions, TS_PACKET_SIZE};

    fn assert_token_wakes_callback(
        config: ProcessorConfig,
        wait_for_callback: impl FnOnce() -> bool,
        rescue: impl FnOnce(),
    ) {
        let (token_sender, token_receiver) = mpsc::channel();
        let (done_sender, done_receiver) = mpsc::channel();
        let owner = thread::spawn(move || {
            let mut processor =
                TSProcessor::new(Report::stderr().expect("report")).expect("processor");
            token_sender
                .send(processor.abort_token())
                .expect("send token");
            let started = processor.start(&config);
            if started.is_ok() {
                processor
                    .wait_for_termination()
                    .expect("wait after cancellation");
            }
            drop(processor);
            done_sender.send(()).expect("send owner completion");
        });
        let token = token_receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("token");
        let waiting = wait_for_callback();
        let requester = thread::spawn(move || token.request());
        let completed = done_receiver.recv_timeout(Duration::from_secs(2));
        // Rescue a regressed implementation before joining its native owner.
        rescue();
        requester.join().expect("requester join");
        owner.join().expect("owner join");
        assert!(waiting, "native callback must reach the queue wait");
        assert!(
            completed.is_ok(),
            "token must wake the blocked native callback"
        );
    }

    #[test]
    fn abort_token_wakes_input_callbacks_during_start_and_processing() {
        let _lock = crate::host::native_test_lock();
        for initially_queued in [false, true] {
            let input = MemoryInput::new(
                NonZeroUsize::new(TS_PACKET_SIZE).expect("capacity"),
                MemoryQueuePolicy::Backpressure,
            )
            .expect("input");
            if initially_queued {
                input.push(&[0x47; TS_PACKET_SIZE]).expect("initial packet");
            }
            assert_token_wakes_callback(
                ProcessorConfig {
                    initial_input_packets: 1,
                    max_input_packets: 1,
                    input: Some(ProcessorInput::Memory(Arc::clone(&input))),
                    output: Some(ProcessorOutput::Native(PluginOptions::without_arguments(
                        "drop",
                    ))),
                    ..ProcessorConfig::default()
                },
                || input.inner.wait_for_waiter(),
                || input.abort(),
            );
        }
    }

    #[test]
    fn abort_token_wakes_backpressured_output_callback() {
        let _lock = crate::host::native_test_lock();
        let output = MemoryOutput::new(
            NonZeroUsize::new(TS_PACKET_SIZE).expect("capacity"),
            MemoryQueuePolicy::Backpressure,
        )
        .expect("output");
        assert_token_wakes_callback(
            ProcessorConfig {
                max_output_packets: 1,
                input: Some(ProcessorInput::Native(PluginOptions::new("null", ["3"]))),
                output: Some(ProcessorOutput::Memory(Arc::clone(&output))),
                ..ProcessorConfig::default()
            },
            || output.inner.wait_for_waiter(),
            || output.abort(),
        );
    }

    #[test]
    fn abort_token_preserves_draining_output_after_wait_and_owner_drop() {
        let _lock = crate::host::native_test_lock();
        let output = MemoryOutput::new(
            NonZeroUsize::new(TS_PACKET_SIZE).expect("capacity"),
            MemoryQueuePolicy::Backpressure,
        )
        .expect("output");
        let mut processor = TSProcessor::new(Report::null().expect("report")).expect("processor");
        let token = processor.abort_token();
        processor
            .start(&ProcessorConfig {
                input: Some(ProcessorInput::Native(PluginOptions::new("null", ["1"]))),
                output: Some(ProcessorOutput::Memory(Arc::clone(&output))),
                ..ProcessorConfig::default()
            })
            .expect("start");
        processor.wait_for_termination().expect("wait");
        token.request();
        drop(processor);
        token.request();
        assert_eq!(
            output.recv_shared().expect("drain").expect("packet").len(),
            TS_PACKET_SIZE
        );
        assert_eq!(output.recv_shared().expect("EOF"), None);
    }

    #[test]
    fn rejects_untyped_memory_plugin_before_native_state_changes() {
        let _lock = crate::host::native_test_lock();
        for name in ["memory", "rustduck-memory"] {
            let report = Report::null().expect("report");
            let mut processor = TSProcessor::new(report).expect("processor");
            let config = ProcessorConfig {
                input: Some(ProcessorInput::Native(PluginOptions::without_arguments(
                    name,
                ))),
                ..ProcessorConfig::default()
            };
            assert!(matches!(
                processor.start(&config),
                Err(Error::InvalidArgument { .. })
            ));
            assert_eq!(processor.state(), HostState::Created);
        }
    }

    #[test]
    fn rejects_negative_options_and_delimiter_in_application_name() {
        let _lock = crate::host::native_test_lock();
        for config in [
            ProcessorConfig {
                buffer_size: -1,
                ..ProcessorConfig::default()
            },
            ProcessorConfig {
                add_start_stuffing: -1,
                ..ProcessorConfig::default()
            },
            ProcessorConfig {
                application_name: "app\u{ffff}-I".to_owned(),
                ..ProcessorConfig::default()
            },
        ] {
            let mut processor =
                TSProcessor::new(Report::null().expect("report")).expect("processor");
            assert!(matches!(
                processor.start(&config),
                Err(Error::InvalidArgument { .. })
            ));
            assert_eq!(processor.state(), HostState::Created);
        }
    }

    #[test]
    fn abort_token_requested_before_start_prevents_blocking_start() {
        let _lock = crate::host::native_test_lock();
        let input = MemoryInput::new(
            NonZeroUsize::new(TS_PACKET_SIZE).expect("capacity"),
            MemoryQueuePolicy::Backpressure,
        )
        .expect("input");
        let mut processor = TSProcessor::new(Report::null().expect("report")).expect("processor");
        let token = processor.abort_token();
        token.request();
        let config = ProcessorConfig {
            initial_input_packets: 1,
            max_input_packets: 1,
            input: Some(ProcessorInput::Memory(Arc::clone(&input))),
            output: Some(ProcessorOutput::Native(PluginOptions::without_arguments(
                "drop",
            ))),
            ..ProcessorConfig::default()
        };
        assert!(matches!(
            processor.start(&config),
            Err(Error::NativeFailure {
                operation: "TSProcessor::start"
            })
        ));
        assert_eq!(processor.state(), HostState::Failed);
    }

    #[test]
    fn abort_token_concurrent_with_start_wait_and_drop_stays_safe() {
        let _lock = crate::host::native_test_lock();
        for _ in 0..8 {
            let mut processor =
                TSProcessor::new(Report::null().expect("report")).expect("processor");
            let token = processor.abort_token();
            let requester = thread::spawn(move || {
                for _ in 0..16 {
                    token.request();
                    thread::yield_now();
                }
            });
            let config = ProcessorConfig {
                input: Some(ProcessorInput::Native(PluginOptions::new("null", ["1"]))),
                output: Some(ProcessorOutput::Native(PluginOptions::without_arguments(
                    "drop",
                ))),
                ..ProcessorConfig::default()
            };
            if processor.start(&config).is_ok() {
                processor
                    .wait_for_termination()
                    .expect("wait after concurrent abort");
            }
            drop(processor);
            requester.join().expect("requester join");
        }
    }

    #[test]
    fn abort_token_is_send_and_sync_and_becomes_a_no_op_after_owner_drop() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<AbortToken>();

        let token = {
            let _lock = crate::host::native_test_lock();
            let report = Report::null().expect("report");
            let processor = TSProcessor::new(report).expect("processor");
            processor.abort_token()
        };
        thread::spawn(move || token.request())
            .join()
            .expect("post-drop request must not access deleted native processor");
    }

    #[test]
    fn failed_native_start_keeps_memory_lease_until_owner_drop() {
        let _lock = crate::host::native_test_lock();
        let report = Report::null().expect("report");
        let input = MemoryInput::new(
            NonZeroUsize::new(TS_PACKET_SIZE).expect("capacity"),
            MemoryQueuePolicy::Drop,
        )
        .expect("input");
        let mut processor = TSProcessor::new(report).expect("processor");
        let config = ProcessorConfig {
            input: Some(ProcessorInput::Memory(Arc::clone(&input))),
            output: Some(ProcessorOutput::Native(PluginOptions::without_arguments(
                "rustduck-definitely-not-a-plugin",
            ))),
            ..ProcessorConfig::default()
        };
        assert!(matches!(
            processor.start(&config),
            Err(Error::NativeFailure {
                operation: "TSProcessor::start"
            })
        ));
        assert_eq!(processor.state(), HostState::Failed);
        assert!(matches!(input.bind(), Err(Error::InvalidState { .. })));
        drop(processor);
        input.bind().expect("lease released after owner deletion");
    }
}
