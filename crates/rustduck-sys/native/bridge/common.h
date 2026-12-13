#ifndef RUSTDUCK_BRIDGE_COMMON_H
#define RUSTDUCK_BRIDGE_COMMON_H

#include "rust/cxx.h"

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <limits>
#include <stdexcept>
#include <vector>

namespace rustduck {

inline long checked_bounded_long(std::int64_t value, std::int64_t min_value,
                                 std::int64_t max_value,
                                 const char *description) {
  if (value < min_value || value > max_value ||
      value < std::numeric_limits<long>::min() ||
      value > std::numeric_limits<long>::max()) {
    throw std::invalid_argument(description);
  }
  return static_cast<long>(value);
}

inline long checked_non_negative_long(std::int64_t value,
                                      const char *description) {
  return checked_bounded_long(value, 0, std::numeric_limits<long>::max(),
                              description);
}

// Validates that a Rust byte slice has an even UTF-16 byte length and ensures
// the pointer passed to TSDuck's `char16_t`-aligned UTF-16 readers satisfies
// `alignof(char16_t)`. Already-aligned slices are borrowed with zero copy.
class AlignedUtf16 final {
public:
  explicit AlignedUtf16(rust::Slice<const std::uint8_t> bytes)
      : AlignedUtf16(bytes.data(), bytes.size()) {}

  explicit AlignedUtf16(const rust::Vec<std::uint8_t> &bytes)
      : AlignedUtf16(bytes.data(), bytes.size()) {}

  const std::uint8_t *data() const noexcept { return data_; }
  std::uint8_t *mutable_data() const noexcept {
    return const_cast<std::uint8_t *>(data_);
  }
  std::size_t size() const noexcept { return size_; }

private:
  AlignedUtf16(const std::uint8_t *ptr, std::size_t size) : size_(size) {
    if (size % sizeof(char16_t) != 0) {
      throw std::invalid_argument("UTF-16 byte length is not aligned");
    }
    if (size == 0) {
      data_ = nullptr;
      return;
    }
    if (reinterpret_cast<std::uintptr_t>(ptr) % alignof(char16_t) == 0) {
      data_ = ptr;
      return;
    }
    storage_.resize(size / sizeof(char16_t));
    std::memcpy(storage_.data(), ptr, size);
    data_ = reinterpret_cast<const std::uint8_t *>(storage_.data());
  }

  std::vector<char16_t> storage_;
  const std::uint8_t *data_ = nullptr;
  std::size_t size_ = 0;
};

} // namespace rustduck

#endif
