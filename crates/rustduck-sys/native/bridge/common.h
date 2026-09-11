#ifndef RUSTDUCK_BRIDGE_COMMON_H
#define RUSTDUCK_BRIDGE_COMMON_H

#include "rust/cxx.h"

#include <cstddef>
#include <cstdint>
#include <stdexcept>

namespace rustduck {

inline const std::uint8_t *utf16_data(rust::Slice<const std::uint8_t> bytes) {
  return bytes.empty() ? nullptr : bytes.data();
}

inline std::size_t utf16_size(rust::Slice<const std::uint8_t> bytes) {
  if (bytes.size() % sizeof(std::uint16_t) != 0) {
    throw std::invalid_argument("UTF-16 byte length is not aligned");
  }
  return bytes.size();
}

} // namespace rustduck

#endif
