#ifndef RUSTDUCK_BRIDGE_TEST_HOOKS_H
#define RUSTDUCK_BRIDGE_TEST_HOOKS_H

#include <cstdint>

enum class RustDuckFailurePoint : std::int32_t {
  ReportConstruct = 1,
  ContextConstruct = 2,
  SectionFileConstruct = 3,
  SectionFileSerialize = 4,
  ProcessorConstruct = 5,
  ProcessorRegisterHandler = 6,
  ProcessorStart = 7,
  SwitcherConstruct = 8,
  SwitcherRegisterHandler = 9,
  SwitcherStart = 10,
  MemoryWriteback = 11,
  MonitorConstruct = 12,
  MonitorStart = 13,
  MonitorWait = 14,
  AnalyzerConstruct = 15,
  AnalyzerFeed = 16,
  AnalyzerSnapshot = 17,
  AnalyzerReset = 18,
  AnalyzerSetBitrateHint = 19,
};

void rustduck_test_set_failure(std::int32_t point, std::int32_t trigger_after,
                               bool unknown);
void rustduck_test_clear_failure();
void rustduck_test_maybe_fail(RustDuckFailurePoint point);

#endif
