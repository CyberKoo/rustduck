#ifndef RUSTDUCK_ABI_PROBE_H
#define RUSTDUCK_ABI_PROBE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct rustduck_tspy_abi_layout {
  uint32_t tsduck_header_version_major;
  uint32_t tsduck_header_version_minor;
  size_t ts_processor_args_size;
  size_t ts_processor_args_align;
  size_t ts_processor_args_offsets[16];
  size_t input_switcher_args_size;
  size_t input_switcher_args_align;
  size_t input_switcher_args_offsets[23];
  size_t uint32_size;
  size_t uint32_align;
  size_t size_t_size;
  size_t size_t_align;
  size_t bool_size;
  size_t bool_align;
  size_t long_size;
  size_t long_align;
} rustduck_tspy_abi_layout;

void rustduck_tspy_query_abi_layout(rustduck_tspy_abi_layout *layout);

#ifdef __cplusplus
}
#endif

#endif
