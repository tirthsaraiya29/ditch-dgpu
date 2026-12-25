#include "runtime/runtime.hpp"

// Translation unit reserved for future heterogeneous pipeline coordinator.
namespace ditch::runtime {
const char* bottleneck_label(bool cpu, bool gpu, bool storage, bool memory) noexcept {
    if (storage) return "storage-bound";
    if (memory) return "memory-bandwidth-bound";
    if (gpu) return "gpu-bound";
    if (cpu) return "cpu-bound";
    return "balanced";
}
} // namespace ditch::runtime
