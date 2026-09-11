#ifndef RUSTDUCK_EXCEPTION_BOUNDARY_H
#define RUSTDUCK_EXCEPTION_BOUNDARY_H

#include <exception>
#include <utility>

// CXX calls rust::behavior::trycatch for every Result-returning C++ bridge
// entry point. The default only catches std::exception; this overload also
// contains unknown exceptions and returns stable, non-sensitive diagnostics.
namespace rust::behavior {
template <typename Try, typename Fail>
void trycatch(Try &&call, Fail &&fail) noexcept {
  try {
    call();
  } catch (const std::exception &) {
    fail("rustduck:standard-exception");
  } catch (...) {
    fail("rustduck:unknown-exception");
  }
}
} // namespace rust::behavior

#endif
