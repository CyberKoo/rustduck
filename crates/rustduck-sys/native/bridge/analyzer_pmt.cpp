#include "rustduck-sys/native/bridge/analyzer_pmt.h"

#include <tsBinaryTable.h>
#include <tsCADescriptor.h>
#include <tsPAT.h>
#include <tsPMT.h>
#include <tsTID.h>

namespace {

void append_ca_descriptors(ts::DuckContext &context,
                           const ts::DescriptorList &list, bool program_level,
                           bool has_elementary_pid,
                           std::uint16_t elementary_pid,
                           std::vector<RustDuckAnalyzerCaValue> &out) {
  for (const auto &descriptor : list) {
    if (descriptor.tag() != ts::DID_MPEG_CA) {
      continue;
    }
    const ts::CADescriptor ca(context, descriptor);
    if (!ca.isValid()) {
      continue;
    }
    out.push_back({ca.cas_id, ca.ca_pid, program_level, has_elementary_pid,
                   elementary_pid});
  }
}

} // namespace

RustDuckAnalyzerPmtCollector::RustDuckAnalyzerPmtCollector(
    ts::DuckContext &context)
    : context_(context), demux_(context, this) {
  demux_.addPID(ts::PID_PAT);
}

void RustDuckAnalyzerPmtCollector::feed_packet(const ts::TSPacket &packet) {
  demux_.feedPacket(packet);
}

void RustDuckAnalyzerPmtCollector::reset() {
  demux_.reset();
  pmt_pids_.clear();
  ca_descriptors_.clear();
  ts::PIDSet filter;
  filter.set(ts::PID_PAT);
  demux_.setPIDFilter(filter);
}

const RustDuckAnalyzerCaMap &
RustDuckAnalyzerPmtCollector::ca_descriptors() const noexcept {
  return ca_descriptors_;
}

void RustDuckAnalyzerPmtCollector::handleTable(ts::SectionDemux &,
                                               const ts::BinaryTable &table) {
  if (table.tableId() == ts::TID_PAT && table.sourcePID() == ts::PID_PAT) {
    handle_pat(table);
  } else if (table.tableId() == ts::TID_PMT) {
    handle_pmt(table);
  }
}

void RustDuckAnalyzerPmtCollector::handle_pat(const ts::BinaryTable &table) {
  const ts::PAT pat(context_, table);
  if (!pat.isValid()) {
    return;
  }
  std::map<std::uint16_t, ts::PID> next;
  ts::PIDSet filter;
  filter.set(ts::PID_PAT);
  for (const auto &[service_id, pmt_pid] : pat.pmts) {
    if (pmt_pid == ts::PID_PAT || pmt_pid >= ts::PID_NULL) {
      continue;
    }
    next.emplace(service_id, pmt_pid);
    filter.set(pmt_pid);
  }
  for (const auto &[service_id, pmt_pid] : pmt_pids_) {
    const auto replacement = next.find(service_id);
    if (replacement == next.end() || replacement->second != pmt_pid) {
      ca_descriptors_.erase(service_id);
    }
  }
  pmt_pids_ = std::move(next);
  demux_.setPIDFilter(filter);
}

void RustDuckAnalyzerPmtCollector::handle_pmt(const ts::BinaryTable &table) {
  const auto service = pmt_pids_.find(table.tableIdExtension());
  if (service == pmt_pids_.end() || table.sourcePID() != service->second) {
    return;
  }
  const ts::PMT pmt(context_, table);
  if (!pmt.isValid() || pmt.service_id != service->first) {
    return;
  }
  auto &descriptors = ca_descriptors_[pmt.service_id];
  descriptors.clear();
  append_ca_descriptors(context_, pmt.descs, true, false, 0, descriptors);
  for (const auto &[elementary_pid, stream] : pmt.streams) {
    append_ca_descriptors(context_, stream.descs, false, true, elementary_pid,
                          descriptors);
  }
}
