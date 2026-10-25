#ifndef RUSTDUCK_BRIDGE_ANALYZER_H
#define RUSTDUCK_BRIDGE_ANALYZER_H

#include "rustduck-sys/native/bridge/analyzer_pmt.h"
#include "rustduck-sys/native/bridge/context.h"

#include <cstdint>
#include <memory>
#include <utility>

#include <tsTSAnalyzer.h>

struct RustDuckAnalyzerReport;
struct RustDuckAnalyzerService;

// The first base releases the context after TSAnalyzer and the PMT collector
// finish destruction. A derived member would release it before the base.
class RustDuckAnalyzerContextLease {
protected:
  explicit RustDuckAnalyzerContextLease(std::shared_ptr<void> context) noexcept
      : context_(std::move(context)) {}

private:
  std::shared_ptr<void> context_;
};

// Verified against TSDuck 3.44.x. RustDuckTSAnalyzer reads TSAnalyzer's
// documented protected analysis state and copies it into an owned bridge model.
// A typed bitrate hint is forwarded through the public
// ts::TSAnalyzer::setBitrateHint() API. Re-review these fields and their
// semantics whenever the header gate changes.
class RustDuckTSAnalyzer final : private RustDuckAnalyzerContextLease,
                                 public ts::TSAnalyzer {
public:
  explicit RustDuckTSAnalyzer(const RustDuckDuckContext &context);

  // Forwards a typed bitrate hint to the public
  // ts::TSAnalyzer::setBitrateHint() API before statistics are recomputed.
  void set_bitrate_hint(double bitrate, std::uint8_t confidence);

  RustDuckAnalyzerReport snapshot();
  void feed(const ts::TSPacket &packet, const ts::TSPacketMetadata &metadata);
  void reset_state();

private:
  // Each builder owns one part of the snapshot so that no single method
  // converts several unrelated model sections at once.
  void build_summary(RustDuckAnalyzerReport &report);
  void build_services(RustDuckAnalyzerReport &report);
  void build_ca_descriptors(RustDuckAnalyzerService &service);
  void build_pids(RustDuckAnalyzerReport &report);

  RustDuckAnalyzerPmtCollector pmt_collector_;
};

std::unique_ptr<RustDuckTSAnalyzer>
rustduck_analyzer_new(const RustDuckDuckContext &context);
void rustduck_analyzer_feed(RustDuckTSAnalyzer &analyzer,
                            rust::Slice<const std::uint8_t> packets);
void rustduck_analyzer_set_bitrate_hint(RustDuckTSAnalyzer &analyzer,
                                        double bitrate,
                                        std::uint8_t confidence);
RustDuckAnalyzerReport rustduck_analyzer_snapshot(RustDuckTSAnalyzer &analyzer);
void rustduck_analyzer_reset(RustDuckTSAnalyzer &analyzer);

#endif
