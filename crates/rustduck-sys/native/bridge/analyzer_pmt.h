#ifndef RUSTDUCK_BRIDGE_ANALYZER_PMT_H
#define RUSTDUCK_BRIDGE_ANALYZER_PMT_H

#include <cstdint>
#include <map>
#include <vector>

#include <tsSectionDemux.h>
#include <tsTableHandlerInterface.h>

struct RustDuckAnalyzerCaValue {
  std::uint16_t cas_id;
  std::uint16_t ca_pid;
  bool program_level;
  bool has_elementary_pid;
  std::uint16_t elementary_pid;
};

using RustDuckAnalyzerCaMap =
    std::map<std::uint16_t, std::vector<RustDuckAnalyzerCaValue>>;

class RustDuckAnalyzerPmtCollector final : private ts::TableHandlerInterface {
public:
  explicit RustDuckAnalyzerPmtCollector(ts::DuckContext &context);

  void feed_packet(const ts::TSPacket &packet);
  void reset();
  const RustDuckAnalyzerCaMap &ca_descriptors() const noexcept;

private:
  void handleTable(ts::SectionDemux &demux, const ts::BinaryTable &table) override;
  void handle_pat(const ts::BinaryTable &table);
  void handle_pmt(const ts::BinaryTable &table);

  ts::DuckContext &context_;
  ts::SectionDemux demux_;
  std::map<std::uint16_t, ts::PID> pmt_pids_;
  RustDuckAnalyzerCaMap ca_descriptors_;
};

#endif
