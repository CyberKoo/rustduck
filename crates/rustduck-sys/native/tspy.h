/*
 * The ABI used by TSDuck's official Python binding.
 *
 * This header is documentation for the Rust declarations in src/lib.rs.  It
 * intentionally contains only the stable C-facing tspy layer exported by
 * libtsduck; it is not a reimplementation of the TSDuck C++ headers.
 */
#ifndef RUSTDUCK_TSPY_H
#define RUSTDUCK_TSPY_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
typedef char16_t tspy_uchar;
#else
typedef uint16_t tspy_uchar;
#endif

typedef void *(*tspy_log_callback)(int severity, const tspy_uchar *message,
                                   size_t size);
typedef bool (*tspy_plugin_callback)(uint32_t event_code,
                                     const tspy_uchar *plugin_name,
                                     size_t plugin_name_size,
                                     size_t plugin_index, size_t plugin_count,
                                     size_t bitrate, size_t plugin_packets,
                                     size_t total_packets, const uint8_t *data,
                                     size_t data_size, size_t data_max_size,
                                     bool data_read_only, void *event_data);

#ifdef __cplusplus
extern "C" {
#endif

typedef struct tspyTSProcessorArgs {
  long ignore_joint_termination;
  long buffer_size;
  long max_flushed_packets;
  long max_input_packets;
  long max_output_packets;
  long initial_input_packets;
  long add_input_stuffing_0;
  long add_input_stuffing_1;
  long add_start_stuffing;
  long add_stop_stuffing;
  long bitrate;
  long bitrate_adjust_interval;
  long receive_timeout;
  long log_plugin_index;
  uint8_t *plugins;
  size_t plugins_size;
} tspyTSProcessorArgs;

typedef struct tspyInputSwitcherArgs {
  long fast_switch;
  long delayed_switch;
  long terminate;
  long reuse_port;
  long first_input;
  long primary_input;
  long cycle_count;
  long buffered_packets;
  long max_input_packets;
  long max_output_packets;
  long sock_buffer;
  long remote_server_port;
  long receive_timeout;
  uint8_t *plugins;
  size_t plugins_size;
  uint8_t *event_command;
  size_t event_command_size;
  uint8_t *event_udp_addr;
  size_t event_udp_addr_size;
  long event_udp_port;
  uint8_t *local_addr;
  size_t local_addr_size;
  long event_ttl;
} tspyInputSwitcherArgs;

uint32_t tspyVersionInteger(void);
void tspyVersionString(uint8_t *buffer, size_t *size);

void *tspyNullReport(void);
void *tspyStdErrReport(void);
void *tspyNewAsyncReport(int severity, bool sync_log, bool timed_log,
                         size_t log_msg_count);
void *tspyNewPySyncReport(tspy_log_callback callback, int severity);
void *tspyNewPyAsyncReport(tspy_log_callback callback, int severity,
                           bool sync_log, size_t log_msg_count);
void tspyDeleteReport(void *report);
void tspyTerminateAsyncReport(void *report);
void tspySetMaxSeverity(void *report, int severity);
void tspyLogReport(void *report, int severity, const uint8_t *message,
                   size_t size);
void tspyReportHeader(int severity, uint8_t *buffer, size_t *size);

void *tspyNewDuckContext(void *report);
void tspyDeleteDuckContext(void *duck);
bool tspyDuckContextSetDefaultCharset(void *duck, const uint8_t *name,
                                      size_t size);
void tspyDuckContextSetDefaultCASId(void *duck, uint16_t cas);
void tspyDuckContextSetDefaultPDS(void *duck, uint32_t pds);
void tspyDuckContextAddStandards(void *duck, uint32_t mask);
uint32_t tspyDuckContextStandards(void *duck);
void tspyDuckContextResetStandards(void *duck, uint32_t mask);
void tspyDuckContextSetTimeReferenceOffset(void *duck, int64_t offset);
bool tspyDuckContextSetTimeReference(void *duck, const uint8_t *name,
                                     size_t size);

void *tspyNewPyPluginEventHandler(tspy_plugin_callback callback);
void tspyDeletePyPluginEventHandler(void *handler);
void tspyPyPluginEventHandlerUpdateData(void *event_data, void *data,
                                        size_t size);

void *tspyNewSectionFile(void *duck);
void tspyDeleteSectionFile(void *section_file);
void tspySectionFileClear(void *section_file);
size_t tspySectionFileBinarySize(void *section_file);
size_t tspySectionFileSectionsCount(void *section_file);
size_t tspySectionFileTablesCount(void *section_file);
void tspySectionFileSetCRCValidation(void *section_file, int mode);
bool tspySectionLoadBuffer(void *section_file, const uint8_t *buffer,
                           size_t size);
void tspySectionSaveBuffer(void *section_file, uint8_t *buffer, size_t *size);
bool tspySectionFileLoadBinary(void *section_file, const uint8_t *name,
                               size_t size);
bool tspySectionFileSaveBinary(void *section_file, const uint8_t *name,
                               size_t size);
bool tspySectionFileLoadXML(void *section_file, const uint8_t *name,
                            size_t size);
bool tspySectionFileSaveXML(void *section_file, const uint8_t *name,
                            size_t size);
bool tspySectionFileSaveJSON(void *section_file, const uint8_t *name,
                             size_t size);
size_t tspySectionFileToXML(void *section_file, uint8_t *buffer, size_t *size);
size_t tspySectionFileToJSON(void *section_file, uint8_t *buffer, size_t *size);
void tspySectionFileReorganizeEITs(void *section_file, int year, int month,
                                   int day);

void *tspyNewSystemMonitor(void *report, const uint8_t *config,
                           size_t config_size);
void tspyDeleteSystemMonitor(void *monitor);
void tspyStartSystemMonitor(void *monitor);
void tspyStopSystemMonitor(void *monitor);
void tspyWaitSystemMonitor(void *monitor);

void tspyPluginEventHandlerRegister(void *registry, void *handler,
                                    uint32_t event_code);
void tspyPluginEventHandlerRegisterInput(void *registry, void *handler);
void tspyPluginEventHandlerRegisterOutput(void *registry, void *handler);

void *tspyNewTSProcessor(void *report);
void tspyDeleteTSProcessor(void *processor);
bool tspyStartTSProcessor(void *processor, const tspyTSProcessorArgs *args);
void tspyAbortTSProcessor(void *processor);
void tspyWaitTSProcessor(void *processor);

void *tspyNewInputSwitcher(void *report);
void tspyDeleteInputSwitcher(void *switcher);
bool tspyStartInputSwitcher(void *switcher, const tspyInputSwitcherArgs *args);
void tspyInputSwitcherSetInput(void *switcher, size_t index);
void tspyInputSwitcherNextInput(void *switcher);
void tspyInputSwitcherPreviousInput(void *switcher);
size_t tspyInputSwitcherCurrentInput(void *switcher);
void tspyStopInputSwitcher(void *switcher);
void tspyWaitInputSwitcher(void *switcher);

#ifdef __cplusplus
}
#endif

#endif
